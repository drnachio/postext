use super::evaluate::{Eval, Part};
use super::{Node, Processor, Rich, Value, field, list, present, s};
use super::{
    ambiguity::WHOLE,
    catalog::language,
    mark::{self, BOUND, UNBOUND},
    particle::gap,
};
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
pub(super) fn family(v: &Value) -> String {
    let f = s(&v["family"]);
    if f.is_empty() {
        let whole = s(&v["literal"]);
        return if whole.is_empty() { s(&v["given"]) } else { whole }.into();
    }
    let particle = s(&v["non-dropping-particle"]);
    join([particle, f], gap(particle, " "))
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
/// Whether a family name is of the kind that comes before the given name with
/// nothing between: Chinese, Japanese or Korean, without other letters.
fn eastern(family: &str) -> bool {
    family.contains(east) && !family.contains(|c: char| c.is_alphanumeric() && !east(c) && !extends(c))
}
/// The marks that go on with a word in kana, "ー".
fn extends(c: char) -> bool {
    matches!(c, 'ー' | 'ｰ')
}
/// Whether a given name opens in one of these scripts. It has no initials.
fn whole(given: &str) -> bool {
    given.chars().find(|c| c.is_alphanumeric()).is_some_and(|c| east(c) || extends(c))
}
/// The first letters of the given names, or all of them where only the
/// initials that the source has already are set again.
pub(super) fn initials(given: &str, with: &str, initialize: bool, hyphen: bool) -> String {
    let mut out = String::new();
    for token in given.split_whitespace() {
        if whole(token) {
            if !out.is_empty() && !out.ends_with([' ', '-']) {
                out.push(' ');
            }
            out += token;
            out.push(' ');
            continue;
        }
        let short = |t: &str| t.trim_end_matches('.').chars().count() == 1;
        let hyphen = hyphen && (initialize || !token.split('-').all(short));
        for (i, joined) in token.split('-').enumerate() {
            // "J.R.R." has three names in it.
            for (k, piece) in joined.split_inclusive('.').enumerate() {
                let letters = piece.trim_end_matches('.');
                let Some(first) = letters.chars().next() else {
                    continue;
                };
                if i > 0 && k == 0 && hyphen {
                    out.truncate(out.trim_end().len());
                    out.push('-');
                }
                let single = letters.len() == first.len_utf8();
                let cut = letters.len() < piece.len();
                if i > 0 && k == 0 && hyphen && initialize && first.is_lowercase() && !single {
                    // "Guo-ping" has one initial.
                    out.truncate(out.trim_end().trim_end_matches('-').len());
                    out.push_str(if with.ends_with(' ') { " " } else { "" });
                    continue;
                }
                if first.is_lowercase() && !single || !initialize && !single {
                    if !out.is_empty() && !out.ends_with([' ', '-']) {
                        out.push(' ');
                    }
                    out += letters;
                    if cut && !first.is_lowercase() {
                        out += with;
                    } else {
                        out += &piece[letters.len()..];
                        out.push(' ');
                    }
                } else if cut {
                    // An abbreviation of several letters keeps them.
                    out.extend(first.to_uppercase());
                    out += &letters[first.len_utf8()..];
                    out += with;
                } else {
                    out.extend(first.to_uppercase());
                    // "TSerendorjiin" writes the sound of its first letter with two.
                    let mut rest = letters[first.len_utf8()..].chars();
                    if first.is_uppercase()
                        && let Some(second) = rest.next().filter(|c| c.is_uppercase())
                        && rest.next().is_some_and(char::is_lowercase)
                    {
                        out.extend(second.to_lowercase());
                    }
                    out += with;
                }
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
    fn name_value(&self, node: &Node, v: &Value, i: usize, level: u8) -> Rich {
        let opt = |k: &str| node.attr(k).or_else(|| self.area.attr(k)).or_else(|| self.p.style.root.attr(k));
        if !s(&v["literal"]).is_empty() {
            let mut out = Rich::text(mark::read(self.p, s(&v["literal"])));
            if let Some(family) = node.elements("name-part").find(|n| n.get("name") == "family") {
                self.decorate(&mut out, family);
            }
            return out;
        }
        if s(&v["family"]).is_empty() {
            return Rich::text(mark::read(self.p, s(&v["given"])));
        }
        // The particle that stays with the name can still go after it.
        let demoted = match self.p.style.root.attr("demote-non-dropping-particle") {
            Some("never") => false,
            Some("sort-only") => self.sorting,
            _ => true,
        };
        let given = s(&v["given"]);
        let mut f = family(v);
        let cjk = eastern(s(&v["family"]));
        let particle = s(&v["dropping-particle"]);
        // These languages put the family name first, and nothing between.
        let eastern = matches!(language(s(field(self.data, "language"))), "zh" | "ja" | "ko" | "vi" | "hu");
        let particle = if eastern || cjk { "" } else { particle };
        let sort = opt("name-as-sort-order");
        let kept = self.p.style.root.get("demote-non-dropping-particle") == "never";
        let inverted = self.sorting || sort == Some("all") || i == 0 && sort == Some("first");
        let short = opt("form") == Some("short");
        let particles = s(&v["non-dropping-particle"]);
        let demoted = demoted && inverted && !eastern && !cjk && !particles.is_empty();
        // French and Russian keep a particle on the line of its family name.
        let tied = !self.bib && !self.sorting && matches!(language(self.p.tag), "fr" | "ru");
        let space = if tied { mark::TIED } else { " " };
        if demoted {
            f = s(&v["family"]).to_owned();
        } else if cjk && whole(given) {
            f = format!("{particles}{}", s(&v["family"]));
        } else if tied && !particles.is_empty() && !s(&v["family"]).is_empty() {
            f = join([particles, s(&v["family"])], gap(particles, space));
        }
        let between = if whole(given) { "" } else { " " };
        let mut given = if cjk && whole(given) || level > 1 || opt("initialize-with").is_none() {
            given.to_owned()
        } else {
            initials(
                given,
                opt("initialize-with").unwrap_or(""),
                opt("initialize") != Some("false"),
                opt("initialize-with-hyphen") != Some("false"),
            )
        };
        if short && level == 0 {
            given.clear();
        }
        let told = level > 0 && !given.is_empty();
        let mut lead = "";
        if (!short || told) && !particle.is_empty() {
            if inverted && self.sorting && kept {
                given = join([particle, given.as_str()], " ");
            } else if inverted {
                given = join([given.as_str(), particle], " ");
            } else {
                lead = particle;
            }
        }
        if demoted {
            given = join([given.as_str(), particles], " ");
        }
        let mut f = Rich::text(mark::read(self.p, &f));
        let mut given = Rich::text(mark::read(self.p, &given));
        for part in node.elements("name-part") {
            let text = if part.get("name") == "family" { &mut f } else { &mut given };
            self.decorate(text, part);
        }
        if !lead.is_empty() {
            let mut whole = Rich::text(mark::read(self.p, lead));
            whole.append(f, gap(lead, space));
            f = whole;
        }
        let suffix = s(&v["suffix"]);
        let mut name = if cjk || inverted || eastern {
            let sep = if cjk {
                between
            } else if eastern || self.sorting {
                " "
            } else {
                opt("sort-separator").unwrap_or(", ")
            };
            f.append(given, sep);
            f
        } else {
            given.append(f, " ");
            given
        };
        // "Bach Jr" has it where the given name tells him from another Bach.
        if (!short || told) && !suffix.is_empty() && !eastern && !cjk {
            let sep = if inverted {
                opt("sort-separator").unwrap_or(", ")
            } else if v["comma-suffix"] == true {
                ", "
            } else {
                " "
            };
            let suffix = if opt("initialize-with").is_some_and(|with| !with.contains('.')) {
                suffix.trim_end_matches('.')
            } else {
                suffix
            };
            name.append(Rich::text(suffix), sep);
        }
        name
    }
    /// From how many names a list is cut, and how many it keeps.
    fn cut(&self, node: &Node) -> (usize, usize) {
        let opt = |k: &str| node.attr(k).or_else(|| self.area.attr(k)).or_else(|| self.p.style.root.attr(k));
        let number = |k: &str| opt(k).and_then(|v| v.parse::<usize>().ok());
        let subsequent = self.position.subsequent && !self.bib;
        let [least, most] = self.limits;
        let threshold = least
            .or_else(|| number("et-al-subsequent-min").filter(|_| subsequent))
            .or_else(|| number("et-al-min"))
            .unwrap_or(usize::MAX);
        let use_first = most
            .or_else(|| number("et-al-subsequent-use-first").filter(|_| subsequent))
            .or_else(|| number("et-al-use-first"))
            .unwrap_or(1);
        (threshold, use_first.max(self.naming.filter(|_| self.role.is_empty()).map_or(0, |n| n.shown)))
    }
    /// Who a list names, to compare it with that of the entry before.
    fn shown(&self, node: &Node, people: &[Value]) -> String {
        let (threshold, use_first) = self.cut(node);
        let show = if people.len() >= threshold { use_first.min(people.len()) } else { people.len() };
        people[..show].iter().map(Value::to_string).collect()
    }
    fn people(&mut self, node: &Node, container: &Node, people: &[Value]) -> Rich {
        let opt = |k: &str| node.attr(k).or_else(|| self.area.attr(k)).or_else(|| self.p.style.root.attr(k));
        let (threshold, use_first) = self.cut(node);
        if opt("form") == Some("count") {
            let all = people.len();
            return Rich::text(if all >= threshold { use_first.min(all) } else { all }.to_string());
        }
        let children = people.iter().take_while(|v| !truncated(v)).count();
        let show = if people.len() >= threshold { use_first.min(children) } else { children };
        let rest = show < people.len();
        let delim = node.attr("delimiter").or_else(|| opt("name-delimiter")).unwrap_or(", ");
        let mut out = Rich::default();
        let and = match opt("and") {
            Some("symbol") => "&",
            Some("text") => self.p.term("and", "", false),
            _ => "",
        };
        // Text between the last of `count` names and its conjunction.
        let precedes = |count: usize| {
            let inverted = matches!(opt("name-as-sort-order"), Some("all" | "first"));
            // The localized CJK conjunction is self-delimiting. For a pair,
            // an explicit serial delimiter still precedes it.
            if and.starts_with(east) {
                if opt("delimiter-precedes-last") == Some("always") && count == 2 { delim } else { "" }
            } else if serial(opt("delimiter-precedes-last").unwrap_or(""), count, inverted) {
                delim
            } else {
                " "
            }
        };
        // The first list of a work has what its citation needs. In the lists
        // after it, everyone is told apart from everyone else, or only from
        // those that the work named before where each citation is looked at
        // alone.
        let long = opt("form") != Some("short");
        let first = if self.role.is_empty() { people } else { &[] };
        let mut near = (long && self.p.style.tells_names).then_some(first).map(|first| {
            let mut near = self.seen.clone();
            near.initials = opt("initialize-with").is_some();
            near.join(first);
            near
        });
        let others = self.naming.and_then(|n| n.others.as_deref()).filter(|_| !self.role.is_empty());
        let mut level = |person: &Value, i: usize| {
            let first = self.naming.filter(|_| self.role.is_empty()).map_or(0, |naming| naming.level(i));
            let near = near.as_mut().is_some_and(|near| {
                near.add(person);
                near.level(person, i) == WHOLE
            });
            others.map_or(first, |others| others.level(person, i)).max(if near { WHOLE } else { 0 })
        };
        for (i, person) in people[..show].iter().enumerate() {
            let item = self.name_value(node, person, i, level(person, i));
            if i != 0 && i == show - 1 && !rest && !and.is_empty() && !self.sorting {
                out.literal(precedes(show));
                out.literal(and);
                if !and.ends_with(east) {
                    out.literal(" ");
                }
                out.push(item);
            } else {
                out.append(item, delim);
            }
        }
        if rest && self.sorting {
            // It sorts as the name 1.x gives the unnamed authors.
            if people.len() < threshold && show > 0 {
                let name = format!("postextetalmark{}", if show > 1 { 'm' } else { 'o' });
                out.append(Rich::text(name), delim);
            }
        } else if rest && show > 0 {
            let last = opt("et-al-use-last") == Some("true") && show + 1 < children;
            if last && children < people.len() {
                // The last one is "and others" itself.
                out.literal(delim);
                out.literal("…");
            }
            if last && children == people.len() {
                out.literal(delim);
                out.literal("… ");
                out.push(self.name_value(
                    node,
                    &people[children - 1],
                    children - 1,
                    level(&people[children - 1], children - 1),
                ));
            } else {
                let etal = container.child("et-al").or_else(|| self.names_parent?.child("et-al"));
                let key = etal.and_then(|n| n.attr("term")).unwrap_or("et-al");
                let term = self.p.term(key, "", false);
                // A list that its author cut short ("and others") keeps the
                // comma of a last name.
                let authored = people.len() < threshold;
                let marked = term.strip_suffix('.').filter(|_| authored && !self.bib);
                let mut tail = marked.map_or_else(|| Rich::text(term), |s| Rich::text(format!("{s}{UNBOUND}.")));
                if let Some(n) = etal {
                    self.decorate(&mut tail, n);
                }
                if authored || last {
                    for run in &mut tail.0 {
                        run.format.italic = self.p.style.italic_others;
                        run.text = run.text.replace('\u{a0}', &BOUND.to_string());
                    }
                }
                let delim = if last {
                    delim
                } else if authored {
                    let given = if and.is_empty() { delim } else { precedes(show + 1) };
                    match given.trim() {
                        "," => ", ",
                        "，" => "， ",
                        wide @ "、" => wide,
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
        self.cut_short |= self.role.is_empty() && rest && people.len() < threshold;
        if let Some(near) = near {
            self.seen = near;
        }
        out
    }
    pub(super) fn names(&mut self, n: &'a Node, depth: usize) -> Result<Part> {
        let mut out = Rich::default();
        // Names after a title do not open the work.
        let late = self.told;
        let parent = self.names_parent.unwrap_or(n);
        let blank = Node::default();
        let node = n.child("name").or_else(|| parent.child("name")).unwrap_or(&blank);
        // What a substitute gives for itself does not take the label.
        let label = n.child("label").or_else(|| parent.child("label").filter(|_| n.kids.is_empty()));
        let before = n.child("name").is_some() && n.kids.first().is_some_and(|k| k.tag == "label");
        let mut roles = "";
        // A word of the style for a work that nobody signs.
        let mut unsigned = false;
        // What follows a title in the place of the author.
        let mut rest = None;
        // One person in both tasks is named once, with a term for the two.
        let both = {
            let mut fields = n.get("variable").split_whitespace();
            let pair = [fields.next(), fields.next()];
            matches!(pair, [Some("editor"), Some("translator")] | [Some("translator"), Some("editor")])
                && present(field(self.data, "editor"))
                && self.data["editor"] == self.data["translator"]
        };
        for role in n.get("variable").split_whitespace().take(if both { 1 } else { usize::MAX }) {
            if self.consumed.contains(role) {
                continue;
            }
            let people = list(field(self.data, role));
            if people.is_empty() {
                continue;
            }
            if people.len() > 10000 {
                return Err(crate::Error::Limit("CSL contributors"));
            }
            if let Some(met) = &mut self.met {
                met.push(role.to_owned());
            }
            let mut v = self.people(node, n, people);
            if roles.is_empty() {
                roles = role;
            }
            if self.bib && !self.printed && self.names_parent.is_none_or(|_| !self.apart) && self.named.is_none() {
                let who = self.shown(node, people);
                if self.repeated.is_some_and(|(before, _)| before == who) {
                    v = Rich::text(self.repeated.map_or("", |(_, words)| words));
                }
                self.named = Some(who);
            }
            if let Some(l) = label.filter(|_| !self.sorting) {
                let plural = match l.get("plural") {
                    "always" => true,
                    "never" => false,
                    _ => people.len() > 1,
                };
                let mut word =
                    Rich::text(self.p.term(if both { "editortranslator" } else { role }, l.get("form"), plural));
                word.map(|t| t.replace('\'', "’"));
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
            out.append(v, n.attr("delimiter").or_else(|| self.p.style.root.attr("names-delimiter")).unwrap_or(""));
        }
        if out.is_empty()
            && let Some(sub) = n.child("substitute")
        {
            let saved = self.names_parent.replace(n);
            let told = std::mem::take(&mut self.told);
            // Each names or text of a condition is a candidate of its own.
            let mut kids = sub.kids.iter().rev().collect::<Vec<_>>();
            while let Some(k) = kids.pop() {
                if k.tag == "choose" {
                    if let Some(case) = k.kids.iter().find(|c| self.matches(c)) {
                        kids.extend(case.kids.iter().rev());
                    }
                    continue;
                }
                self.opening = None;
                let mut candidate = self.node(k, depth + 1)?;
                // After names with a form of their own, 1.x does not look
                // for a repeated author.
                self.apart |= k.child("name").is_some();
                if !candidate.v.is_empty() || candidate.hit {
                    unsigned = !self.told && self.role.is_empty();
                    // Only the title stands for the author, and not what
                    // the style writes after it: "Title (2nd ed., 2006)".
                    let more = self.opening.take().is_some_and(|first| {
                        k.tag != "names" && first.0.iter().any(|r| !r.text.is_empty()) && {
                            let (first, all) = (first.plain(), candidate.v.plain());
                            mark::stripped(&first) != mark::stripped(&all)
                        }
                    });
                    if more && self.lead.is_empty() && saved.is_none() && !late {
                        for name in self.pending.drain(..) {
                            self.consumed.remove(&name);
                        }
                        self.opens = true;
                        candidate = self.node(k, depth + 1)?;
                        self.opens = false;
                        rest = Some(candidate.v);
                        candidate.v = self.opening.take().unwrap_or_default();
                    }
                    out = candidate.v;
                    break;
                }
            }
            self.told |= told;
            self.names_parent = saved;
            if self.names_parent.is_none() {
                self.pending.clear();
            }
        }
        if out.is_empty() && self.sorting && node.get("form") == "count" {
            out = Rich::text(" ");
        }
        if !out.is_empty() && self.role.is_empty() {
            self.role = roles;
        }
        if !out.is_empty() && self.lead.is_empty() && self.names_parent.is_none() && !late {
            self.lead = out.clone();
            self.printed = true;
            if self.suppress && !(unsigned && self.cite.suppress_author) {
                // The group that holds them keeps its other words.
                let mut part = Part::variable(rest.unwrap_or_default());
                part.hit = true;
                return Ok(part);
            }
        }
        Ok(Part::variable(out))
    }
}
