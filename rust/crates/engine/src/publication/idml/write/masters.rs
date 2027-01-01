//! Deduplicate authored page furniture by configuration identity. A
//! literal that still requires inline interpretation stays on its page.
use super::{
    Ids, Writer,
    geometry::{Guides, inside},
    input::{Furniture, Item, Sheet, Text},
    markup::{Attr, N, part},
    parts::Part,
    story::Entry,
};
use crate::Result;
use crate::utf16::Utf16 as _;
use indexmap::IndexMap;
use serde_json::Value;
use std::{
    collections::{BTreeSet, HashMap, HashSet},
    fmt::Write,
};
use unicode_normalization::UnicodeNormalization;

const PAGE: char = '\u{e000}';
const TITLE: char = '\u{e001}';
const VARIABLE: &str = "Chapter Title";
fn template(raw: &str) -> Option<String> {
    let s = raw.replace("{pageNumber}", "\u{e000}").replace("{chapterTitle}", "\u{e001}");
    (!s.trim().is_empty() && !s.contains(['{', '}', '*', '_', '\\', '[', ']', '`', '\n'])).then_some(s)
}
fn key(text: &str) -> String {
    text.nfc().flat_map(char::to_lowercase).filter(|c| c.is_alphanumeric() || *c == '…').collect()
}
fn element<'a>(config: &'a Value, b: &Furniture) -> Option<&'a Value> {
    if let Some(v) = b.config_path.as_deref().and_then(|path| config.pointer(path))
        && v.is_object()
        && b.element_id.as_ref().is_none_or(|id| v["id"] == *id)
    {
        return Some(v);
    }
    let id = b.element_id.as_deref()?;
    ["header", "footer"]
        .into_iter()
        .flat_map(|k| config[k]["elements"].as_array().into_iter().flatten())
        .find(|e| e["id"] == id)
}
struct Template {
    at: usize,
    text: Option<(String, Option<String>)>,
}
#[derive(Default)]
pub(super) struct FurniturePlan {
    pub taken: Vec<bool>,
    /// The page has a running head or foot, on a master or not.
    set: bool,
    keys: BTreeSet<String>,
    roles: BTreeSet<String>,
    items: Vec<Template>,
}
impl FurniturePlan {
    pub fn new(page: &Sheet, config: &Value, active: bool, titles: &mut HashSet<String>) -> Self {
        let mut plan = Self { taken: vec![false; page.items.len()], ..Default::default() };
        let Some(start) = page.start.filter(|_| active) else { return plan };
        plan.set = true;
        let mut groups = vec![Vec::new(); page.blocks.len()];
        for (i, it) in page.items.iter().enumerate().skip(start) {
            if let Some(j) = page.blocks.iter().position(|b| inside(b.bbox, it.center())) {
                groups[j].push(i)
            }
        }
        for (b, group) in page.blocks.iter().zip(groups) {
            let Some(name) = b.config_path.as_ref().or(b.element_id.as_ref()).filter(|s| !s.is_empty()) else {
                continue;
            };
            if group.is_empty() {
                continue;
            }
            let el = element(config, b).unwrap_or(&Value::Null);
            let mut replace = None;
            if b.kind == "text" {
                let Some(content) = el["content"].as_str().and_then(template) else { continue };
                let mut texts = group.iter().filter_map(|&i| page.items[i].text());
                let Some(t) = texts.next() else { continue };
                if texts.next().is_some() || t.lines.first().is_none_or(|l| l.runs.is_empty()) {
                    continue;
                }
                if content == "\u{e001}" {
                    let own = key(&t.lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>().join(" "));
                    if !own.is_empty() {
                        titles.insert(own);
                    }
                }
                // The text of a running head is centred unless it says more.
                let align = el["align"].as_str().unwrap_or("center");
                let align = matches!(align, "left" | "right" | "center").then(|| align.to_owned());
                replace = Some((content, align));
            }
            plan.keys.insert(name.clone());
            plan.roles.insert(el["pages"].as_str().unwrap_or("all").to_owned());
            for i in group {
                plan.taken[i] = true;
                let text = if page.items[i].text().is_some() { replace.take() } else { None };
                plan.items.push(Template { at: i, text })
            }
        }
        plan
    }
}
struct Master {
    id: String,
    sides: [Option<usize>; 2],
}
fn assign(ids: &mut Ids, plans: &[FurniturePlan], left: &[bool], facing: bool) -> Vec<Master> {
    let mut groups = IndexMap::<&BTreeSet<String>, (usize, [Option<usize>; 2])>::new();
    for (i, p) in plans.iter().enumerate() {
        if p.keys.is_empty() {
            continue;
        }
        let (count, sides) = groups.entry(&p.keys).or_default();
        *count += 1;
        sides[usize::from(!left[i])].get_or_insert(i);
    }
    let mut groups = groups.into_iter().collect::<Vec<_>>();
    if facing {
        groups.sort_by_key(|(_, v)| std::cmp::Reverse(v.0))
    }
    let mut masters = Vec::<Master>::new();
    for (keys, (_, sides)) in groups {
        for (side, index) in sides.into_iter().enumerate() {
            let Some(i) = index else { continue };
            let previous = masters.iter_mut().find(|m| {
                m.sides[side].is_none() && m.sides[1 - side].is_some_and(|j| !plans[j].keys.is_disjoint(keys))
            });
            if let Some(m) = previous {
                m.sides[side] = Some(i)
            } else {
                let mut sides = [None; 2];
                sides[side] = Some(i);
                masters.push(Master { id: ids.next(), sides })
            }
        }
    }
    if !facing {
        return masters;
    }
    let mut pairs = HashMap::<_, usize>::new();
    // Openers and blanks have no furniture, and do not part two pages.
    let set = (0..plans.len()).filter(|&i| plans[i].set).collect::<Vec<_>>();
    for w in set.windows(2) {
        if left[w[0]] && !left[w[1]] {
            *pairs.entry((&plans[w[0]].keys, &plans[w[1]].keys)).or_default() += 1
        }
    }
    let mut removed = HashSet::new();
    for i in 0..masters.len() {
        let [Some(a), None] = masters[i].sides else { continue };
        let mut best = None;
        let mut most = 0;
        for (j, m) in masters.iter().enumerate() {
            let [None, Some(b)] = m.sides else { continue };
            if removed.contains(&j) || plans[a].roles != plans[b].roles {
                continue;
            }
            let n = pairs.get(&(&plans[a].keys, &plans[b].keys)).copied().unwrap_or(0);
            if n > most {
                most = n;
                best = Some(j)
            }
        }
        if let Some(j) = best {
            masters[i].sides[1] = masters[j].sides[1];
            removed.insert(j);
        }
    }
    masters.into_iter().enumerate().filter_map(|(i, m)| (!removed.contains(&i)).then_some(m)).collect()
}

impl Writer<'_> {
    pub(super) fn is_title(&self, t: &Text) -> bool {
        if self.titles.is_empty() {
            return false;
        }
        let title = key(&t
            .lines
            .iter()
            .map(|l| if l.added_hyphen { l.text.strip_suffix('-').unwrap_or(&l.text) } else { &l.text })
            .collect::<String>());
        !title.is_empty()
            && (self.titles.contains(&title)
                || self
                    .titles
                    .iter()
                    .any(|k| k.utf16_len() > 4 && k.strip_suffix('…').is_some_and(|s| title.starts_with(s))))
    }
    fn master_content(&mut self, plan: &FurniturePlan, page: &Sheet) -> Result<String> {
        let mut out = String::new();
        let start = self.book.stories.len();
        for element in &plan.items {
            let it = &page.items[element.at];
            if let Item::Text(t) = it {
                let mut e = Entry::new(t);
                if let Some((template, alignment)) = &element.text {
                    let v = e.text.to_mut();
                    v.lines.truncate(1);
                    let l = &mut v.lines[0];
                    let width = l.runs.iter().map(|r| r.width).sum();
                    l.runs.truncate(1);
                    l.text = template.clone();
                    l.map = vec![-1; template.utf16_len()];
                    if let Some(align) = alignment {
                        l.align = align.clone()
                    }
                    l.runs[0].text = template.clone();
                    l.runs[0].text_start = Some(0);
                    l.runs[0].width = width;
                }
                self.edition_label(&mut e);
                out.push_str(&self.frame(&[e], Default::default()));
            } else {
                self.graphic(&mut out, it, page.index)?
            }
        }
        for story in &mut self.book.stories[start..] {
            if !story.xml.contains([PAGE, TITLE]) {
                continue;
            }
            let xml = story.xml.replace(PAGE, "<?ACE 18?>");
            let mut result = String::new();
            for (i, s) in xml.split(TITLE).enumerate() {
                if i > 0 {
                    write!(
                        result,
                        r#"</Content><TextVariableInstance Self="{}" Name="{VARIABLE}" ResultText="{VARIABLE}" AssociatedTextVariable="dTextVariablen{VARIABLE}"/><Content>"#,
                        self.ids.next()
                    )?;
                }
                result.push_str(s);
            }
            story.xml = result.replace("<Content></Content>", "");
        }
        Ok(out)
    }
    pub(super) fn masters(&mut self, plans: &[FurniturePlan], pages: &[Sheet]) -> Result<()> {
        let left = self.book.pages.iter().map(|p| p.space.left).collect::<Vec<_>>();
        let facing = self.book.facing;
        let masters = assign(&mut self.ids, plans, &left, facing);
        if masters.is_empty() {
            return Ok(());
        }
        let mut by_side = HashMap::new();
        for m in &masters {
            for (i, side) in m.sides.iter().enumerate() {
                if let Some(page) = side {
                    by_side.insert((i, &plans[*page].keys), m.id.as_str());
                }
            }
        }
        for (page, plan) in self.book.pages.iter_mut().zip(plans) {
            page.master = by_side.get(&(usize::from(!page.space.left), &plan.keys)).map(|&s| s.to_owned())
        }
        self.master = true;
        self.threaded = false;
        for (i, m) in masters.into_iter().enumerate() {
            self.cancel.check()?;
            let mut prefix = char::from(b'A' + (i % 26) as u8).to_string();
            if i >= 26 {
                write!(prefix, "{}", i / 26)?
            }
            let roles = m
                .sides
                .iter()
                .flatten()
                .flat_map(|&n| plans[n].roles.iter().map(String::as_str))
                .collect::<BTreeSet<_>>();
            let base = match (roles.len(), roles.first()) {
                (1, Some(&"opener")) => "Opener",
                (1, Some(&"body")) => "Body",
                _ => "Master",
            };
            let mut xml = part("MasterSpread");
            let id = m.id;
            let count = if facing { 2 } else { 1 };
            write!(
                xml,
                r#"<MasterSpread Self="{id}" ItemTransform="1 0 0 1 0 0" Name="{prefix}-{base}" NamePrefix="{prefix}" BaseName="{base}" ShowMasterItems="true" PageCount="{count}" OverriddenPageItemProps="" PrimaryTextFrame="n">"#
            )?;
            let mut items = String::new();
            for n in 0..count {
                let side = n + 2 - count;
                let at = m.sides[side];
                let page = at.map(|j| &self.book.pages[j]);
                let s = page.unwrap_or(&self.book.pages[0]).space;
                let x = if side == 0 { -s.width } else { 0. };
                write!(
                    xml,
                    r#"<Page Self="{id}p{n}" Name="{prefix}" AppliedMaster="n" GeometricBounds="0 0 {} {}" ItemTransform="1 0 0 1 {} {}" MasterPageTransform="1 0 0 1 0 0">"#,
                    N(s.height),
                    N(s.width),
                    N(x),
                    N(-s.height / 2.)
                )?;
                let guides = page.map(|p| &p.guides);
                xml.push_str(
                    &guides
                        .unwrap_or(&Guides::default())
                        .xml(s.width, page.and_then(|p| p.space.margins).unwrap_or_default()),
                );
                xml.push_str("</Page>");
                if let Some(j) = at {
                    self.space = s;
                    self.k = s.k;
                    items.push_str(&self.master_content(&plans[j], &pages[j])?)
                }
            }
            xml.push_str(&items);
            xml.push_str("</MasterSpread></idPkg:MasterSpread>");
            self.book.masters.push(Part { id, xml });
        }
        if self.book.stories.iter().any(|s| s.xml.contains(VARIABLE)) {
            let style = self
                .title_styles
                .iter()
                .rev()
                .max_by_key(|(_, n)| *n)
                .map_or("ParagraphStyle/$ID/NormalParagraphStyle", |(s, _)| s);
            write!(
                self.book.variables,
                r#"<TextVariable Self="dTextVariablen{VARIABLE}" Name="{VARIABLE}" VariableType="MatchParagraphStyleType"><MatchParagraphStylePreference AppliedParagraphStyle="{}" SearchStrategy="LastOnPage" ChangeCase="None" DeleteEndPunctuation="false" TextBefore="" TextAfter=""/></TextVariable>"#,
                Attr(style)
            )?;
        }
        self.master = false;
        Ok(())
    }
}
