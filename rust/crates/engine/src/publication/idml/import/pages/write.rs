//! Resolve thread continuations once, then emit the page fences and
//! deduplicate templates by snapped placement, preserving original geometry.
use super::*;
use std::hash::{DefaultHasher, Hash, Hasher};
mod cover;
mod frame;
#[derive(Default)]
struct Links {
    first: Option<Address>,
    next: HashMap<*const Item, Address>,
    runs_in: HashSet<*const Item>,
}
#[derive(Default)]
pub(in super::super) struct Templates {
    buckets: HashMap<u64, Vec<usize>>,
    pub all: Vec<Value>,
}
fn snapped(f: &Value) -> Value {
    let snap = |v: &Value| rounded(v["value"].as_f64().unwrap_or_default() / 2.835, 1.) * 2.835;
    let mut f = f.clone();
    let p = &mut f["placement"];
    let o = &p["offset"];
    p["offset"] = json!({"x":snap(&o["x"]),"y":snap(&o["y"])});
    let s = &p["size"];
    p["size"] = json!({"w":snap(&s["width"]),"h":snap(&s["height"])});
    f
}
impl Templates {
    fn template(&mut self, doc: &Document, sheet: &Sheet<'_>, frames: Vec<Value>, snap: bool) -> String {
        let mut h = DefaultHasher::new();
        for f in &frames {
            if snap { snapped(f).hash(&mut h) } else { f.hash(&mut h) }
        }
        sheet.decoration.hash(&mut h);
        let bucket = self.buckets.entry(h.finish()).or_default();
        for &i in bucket.iter() {
            let t = &self.all[i];
            let deco = t["decoration"]["elements"].as_array().map(Vec::as_slice).unwrap_or_default();
            if deco == sheet.decoration
                && t["frames"].as_array().is_some_and(|fs| {
                    if snap { fs.iter().map(snapped).eq(frames.iter().map(snapped)) } else { fs == &frames }
                })
            {
                return format!("page-{}", i + 1);
            }
        }
        let p = sheet.page;
        let id = format!("page-{}", self.all.len() + 1);
        let master = p
            .applied_master
            .as_ref()
            .and_then(|k| doc.layout.master_spreads.iter().find(|m| m.id == *k))
            .and_then(|m| m.name.as_deref())
            .filter(|s| !s.is_empty());
        let mut name = format!("Page {}", p.name);
        if let Some(m) = master {
            name.push_str(&format!(" ({m})"))
        }
        let mut t = json!({"id":id,"name":name,"area":"trim","header":false,"footer":false});
        t["frames"] = Value::Array(frames);
        if !sheet.decoration.is_empty() {
            t["decoration"] = json!({"elements":sheet.decoration})
        }
        bucket.push(self.all.len());
        self.all.push(t);
        id
    }
}
#[derive(Default)]
struct Fence {
    cover: bool,
    text: String,
    title: Option<String>,
    pieces: Vec<String>,
    attrs: Vec<String>,
    runs_in: bool,
    backwards: usize,
}
impl Fence {
    fn add(&mut self, s: &Slot<'_>) {
        match &s.content {
            Content::Picture(Some(id)) => self.pieces.push(format!("::resource{{id=\"{id}\" slot=\"{}\"}}", s.name)),
            Content::Box if s.style.is_some() => self.pieces.push(format!(":::frame{{slot=\"{}\"}}\n:::", s.name)),
            _ => {}
        }
    }
    fn text<'a>(&mut self, ctx: &mut Context<'a>, s: &Slot<'a>, t: Source<'a>) -> Result<()> {
        ctx.counts.stories += 1;
        let page = s.leaf.page;
        let anchor = ctx.page_anchor.get(page.id.as_str()).cloned();
        let mut env = BlockEnv { target: Target::Frame, page_name: Some(&page.name), ..Default::default() };
        let chunks = ctx.blocks(t.p, &mut env)?;
        if self.title.is_none() {
            self.title = chunks.iter().find(|c| c.kind == Kind::Heading).map(|c| c.title.clone());
        }
        let mut body = join(&chunks);
        if !env.pending.carry.is_empty() {
            if !body.is_empty() {
                body.push_str("\n\n")
            }
            body.push_str(&env.pending.carry.concat())
        }
        if !env.pending.notes.is_empty() {
            body.push_str("\n\n");
            body.push_str(&env.pending.notes.join("\n\n"))
        }
        if let Some(id) = anchor {
            let tag = format!("{{#{id}}}");
            if !self.pieces.iter().any(|p| p.contains(&tag)) {
                body.insert_str(0, &format!(":anchor{tag}"))
            }
        }
        if !body.trim().is_empty() {
            self.pieces.push(format!(":::frame{{slot=\"{}\"}}\n{body}\n:::", s.name))
        }
        Ok(())
    }
    fn finish(&mut self, sheet: &Sheet<'_>, template: &str) {
        self.attrs.extend(sheet.words.iter().map(|(k, v)| format!("{k}=\"{v}\"")));
        let attrs = if self.attrs.is_empty() { String::new() } else { format!(" {}", self.attrs.join(" ")) };
        let id = if self.cover { String::new() } else { format!(" id=\"p{}\"", sheet.page.index + 1) };
        self.text = format!(
            "::::page{{template=\"{template}\"{id}{attrs}}}\n{}{}::::",
            self.pieces.join("\n\n"),
            if self.pieces.is_empty() { "" } else { "\n" }
        );
        self.pieces.clear();
        self.attrs.clear();
    }
}
#[derive(Default)]
struct Chapters {
    all: Vec<Chapter>,
    current: Vec<String>,
    name: Option<String>,
}
impl Chapters {
    fn flush(&mut self, doc: &Document) {
        if self.current.is_empty() {
            return;
        }
        let title = self
            .name
            .take()
            .or_else(|| doc.title.clone())
            .or_else(|| doc.design.name.clone())
            .unwrap_or_else(|| format!("Pages {}", self.all.len() + 1));
        self.all.push(Chapter { title, markdown: self.current.join("\n\n") + "\n" });
        self.current.clear();
    }
}
impl<'a> Sheets<'a> {
    fn links(&self, t: Source<'a>) -> Links {
        let mut links = Links::default();
        let mut min = usize::MAX;
        for f in t.frames {
            if let Some(&addr) = self.by_item.get(f.item.id.as_str()) {
                if addr.page > min {
                    links.runs_in.insert(from_ref(f.item));
                }
                min = min.min(addr.page);
                links.first.get_or_insert(addr);
            }
        }
        let mut next = None;
        for f in t.frames.iter().rev() {
            if let Some(a) = next {
                links.next.insert(from_ref(f.item), a);
            }
            if let Some(&a) = self.by_item.get(f.item.id.as_str()) {
                next = Some(a)
            }
        }
        links
    }
    pub(super) fn write(&self, ctx: &mut Context<'a>) -> Result<Vec<Chapter>> {
        let mut templates = Templates::default();
        let mut fences = Vec::new();
        let mut written = HashSet::new();
        let mut links = HashMap::new();
        let mut backwards = 0;
        for (page, sheet) in self.all.iter().enumerate() {
            checkpoint(ctx.cancel)?;
            let mut fence = Fence::default();
            let mut frames = Vec::with_capacity(sheet.slots.len());
            let mut zs = sheet.slots.iter().map(|s| s.leaf.z).collect::<Vec<_>>();
            zs.sort_by(f64::total_cmp);
            zs.dedup();
            for &slot in &sheet.order {
                checkpoint(ctx.cancel)?;
                let a = Address { page, slot };
                let s = &sheet.slots[slot];
                let info = s.text().map(|t| &*links.entry(t.story.id.as_str()).or_insert_with(|| self.links(t)));
                let layer = 1 + zs.partition_point(|z| *z < s.leaf.z);
                frames.push(self.frame(ctx, a, layer, info, &mut fence));
                fence.add(s);
                if let Some(t) = s.text()
                    && (s.repeated() || !written.contains(t.story.id.as_str()))
                {
                    if !s.on_path && info.and_then(|v| v.first).is_some_and(|first| first != a) {
                        continue;
                    }
                    if !s.repeated() {
                        written.insert(t.story.id.as_str());
                    }
                    fence.text(ctx, s, t)?;
                }
            }
            let template = templates.template(ctx.doc, sheet, frames, true);
            fence.finish(sheet, &template);
            backwards += fence.backwards;
            fences.push(fence)
        }
        if backwards > 0 {
            ctx.rep.count(
                "threadBackwards",
                Loss,
                "A thread that goes back to an earlier page is cut: the text stays in the frames before the jump",
                None,
                backwards,
            );
        }
        for (&key, id) in &ctx.page_anchor {
            let tag = format!("{{#{id}}}");
            if !fences.iter().any(|f| f.text.contains(&tag)) {
                let name = ctx.page(key).map(|p| p.name.as_str()).unwrap_or(id);
                ctx.rep.add(
                    "pageLinkTarget",
                    Warning,
                    "A link points at a page with no text of its own to carry the anchor; the link leads nowhere",
                    Some(name),
                )
            }
        }
        let mut loose = Vec::new();
        for t in &ctx.plan.stories {
            checkpoint(ctx.cancel)?;
            if written.contains(t.story.id.as_str()) {
                continue;
            }
            let mut env = BlockEnv::default();
            let body = join(&ctx.blocks(&t.paragraphs, &mut env)?);
            ctx.counts.stories += 1;
            ctx.rep.add("storyOffPage",Warning,"A story that stands on no page of its own (the pasteboard, a frame the options left out) is set as running text after the pages",Some(prefix(&body,60)));
            if !body.trim().is_empty() {
                loose.push(body);
                loose.extend(env.pending.notes)
            }
        }
        let sections: HashMap<_, _> = ctx
            .doc
            .design
            .sections
            .iter()
            .skip(1)
            .filter(|s| !s.page_start.is_empty())
            .map(|s| (&s.page_start, s))
            .collect();
        let mut chapters = Chapters::default();
        for (sheet, f) in self.all.iter().zip(fences) {
            if let Some(s) = sections.get(&sheet.page.id) {
                if !f.runs_in {
                    chapters.flush(ctx.doc)
                }
                chapters.current.push(setup::directive(&mut ctx.rep, s));
            }
            if chapters.name.is_none() {
                chapters.name = f.title.filter(|s| !s.is_empty())
            }
            chapters.current.push(f.text);
        }
        chapters.current.extend(loose);
        chapters.flush(ctx.doc);
        ctx.templates(templates.all);
        Ok(chapters.all)
    }
}
impl Context<'_> {
    pub fn templates(&mut self, list: Vec<Value>) {
        self.counts.templates = list.len();
        if !list.is_empty() {
            self.config.insert("pageTemplates".into(), Value::Array(list));
        }
    }
}
