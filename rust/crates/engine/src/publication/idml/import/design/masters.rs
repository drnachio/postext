use super::*;
use std::collections::{HashMap, HashSet};
#[derive(Default)]
struct Heads {
    header: Vec<Value>,
    footer: Vec<Value>,
    words: Words,
}
impl Heads {
    fn draw(&mut self, ctx: &mut Context<'_>, p: &Page, prefix: &str, role: Option<&str>) -> Result<()> {
        checkpoint(ctx.cancel)?;
        let parity = ctx.parity(p);
        let side = match p.side {
            Side::Single => "",
            Side::Left => "l",
            Side::Right => "r",
        };
        for (i, mi) in ctx.plan.items.master_items(p).into_iter().enumerate() {
            let name = mi.master.name.as_deref().unwrap_or("");
            let o = Element {
                m: mi.to_page,
                id: format!("{prefix}{side}{}", i + 1),
                parity,
                place: &format!("master {name}"),
            };
            let out = if mi.bounds.center().y > p.bounds.height() / 2. { &mut self.footer } else { &mut self.header };
            let first = out.len();
            ctx.master(mi.item, o, &mut self.words, out)?;
            if let Some(role) = role {
                for el in &mut out[first..] {
                    el["pages"] = json!(role)
                }
            }
        }
        Ok(())
    }
}
impl Context<'_> {
    pub fn parity(&self, p: &Page) -> Option<&'static str> {
        let recto = if self.doc.resources.preferences.right_to_left { Side::Left } else { Side::Right };
        if p.side == Side::Single {
            None
        } else if p.side == recto {
            Some("odd")
        } else {
            Some("even")
        }
    }
    fn openers(&mut self) -> Result<HashSet<isize>> {
        let mut pages = HashSet::new();
        for t in &self.plan.stories {
            checkpoint(self.cancel)?;
            let frames = t
                .frames
                .iter()
                .filter(|f| f.page_index >= 0)
                .filter_map(|f| f.bounds.map(|b| (f.page_index, b.width() * b.height())))
                .collect::<Vec<_>>();
            let Some(&(last, _)) = frames.last() else { continue };
            let mut offsets = Vec::new();
            let mut total = 0;
            for p in t.paragraphs.iter() {
                let id = self.looks.ensure(p);
                let text = own_text(p);
                if self.looks.all[id].role == Role::Heading(1) && !text.trim().is_empty() {
                    offsets.push(total)
                }
                total += text.encode_utf16().count() + 1;
            }
            if offsets.is_empty() {
                continue;
            }
            let area = frames.iter().map(|(_, a)| *a).sum::<f64>();
            let mut cum = 0.;
            let mut iter = frames.into_iter();
            let mut page = last;
            for offset in offsets {
                while cum <= offset as f64 {
                    let Some((i, a)) = iter.next() else { break };
                    page = i;
                    cum += if area > 0. { a / area * total as f64 } else { total as f64 }
                }
                pages.insert(page);
            }
        }
        Ok(pages)
    }
    fn running_heads(&mut self, h: &mut Heads) -> Result<()> {
        let Some(main) = self.main_master.filter(|_| self.opt.master_items) else { return Ok(()) };
        let shown =
            |p: &Page| self.plan.items.master_items(p).into_iter().map(|mi| mi.item.id.as_str()).collect::<Vec<_>>();
        let mut main_shows = HashMap::new();
        let mut main_pages = Vec::new();
        for p in self.doc.layout.pages() {
            checkpoint(self.cancel)?;
            if p.applied_master.as_ref() == Some(&main.id) && !main_shows.contains_key(&p.side) {
                main_shows.insert(p.side, shown(p));
                main_pages.push(p)
            }
        }
        let mut others = IndexMap::<&str, Vec<&Page>>::new();
        for p in self.doc.layout.pages() {
            checkpoint(self.cancel)?;
            let key = p.applied_master.as_deref().unwrap_or("");
            if key == main.id || shown(p) == main_shows.get(&p.side).map(Vec::as_slice).unwrap_or_default() {
                continue;
            }
            others.entry(key).or_default().push(p)
        }
        let mut openers = self.openers()?;
        let mut opener = None;
        let mut most = 0;
        for (&key, pages) in &others {
            let on = pages.iter().filter(|p| openers.contains(&p.index)).count();
            if on > most && on as f64 >= pages.len() as f64 * 0.6 {
                opener = Some(key);
                most = on
            }
        }
        let masters = &self.doc.layout.master_spreads;
        if opener.is_none()
            && self.plan.stories.iter().any(|t| t.frames.iter().any(|f| threads::label(f.item).is_some()))
        {
            let named = others
                .keys()
                .copied()
                .filter(|&key| {
                    !key.is_empty()
                        && masters.iter().find(|m| m.id == key).and_then(|m| m.base_name.as_deref()) == Some("Opener")
                })
                .collect::<Vec<_>>();
            if let &[k] = &named[..] {
                opener = Some(k);
                openers.extend(others[k].iter().map(|p| p.index))
            }
        }
        for p in main_pages {
            h.draw(self, p, "m", opener.map(|_| "body"))?
        }
        let describe = |key: &str, pages: &[&Page], label: &str| {
            let name = if key.is_empty() {
                "no master"
            } else {
                masters.iter().find(|m| m.id == key).and_then(|m| m.name.as_deref()).unwrap_or(key)
            };
            let list = pages.iter().take(6).map(|p| p.name.as_str()).collect::<Vec<_>>().join(", ");
            format!("{name}: {label}{list}")
        };
        if let Some(key) = opener {
            let mut seen = HashSet::new();
            let pages = &others[key];
            for &p in pages {
                if openers.contains(&p.index) && seen.insert(p.side) {
                    h.draw(self, p, "o", Some("opener"))?
                }
            }
            self.rep.add("openerMaster",Info,"The pages where chapters open apply a master of their own: what it draws is set on the book's chapter openers, and the main master's running heads are kept off them",Some(&describe(key,pages,"")))
        }
        for (key, list) in others {
            if Some(key) != opener {
                self.rep.count("otherMasters",Warning,r#"In a flowing book the body pages take the running heads and artwork of the main master: pages that apply another master, or none, and show something else in InDesign are not told apart and print the main master's (layout: "pages" keeps each page's own)"#,Some(&describe(key,&list,"page ")),list.len())
            }
        }
        Ok(())
    }
    pub fn heads(&mut self) -> Result<Words> {
        let mut h = Heads::default();
        self.running_heads(&mut h)?;
        for (key, values) in [("header", h.header), ("footer", h.footer)] {
            let mut v = Map::new();
            v.insert("elements".into(), Value::Array(values));
            self.config.insert(key.into(), Value::Object(v));
        }
        Ok(h.words)
    }
}
