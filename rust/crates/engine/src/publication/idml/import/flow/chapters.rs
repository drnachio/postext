use super::*;
use std::cmp::Reverse;
impl<'a> Flow<'a> {
    pub fn numbering(&mut self, ctx: &mut Context<'a>) {
        let page_at = ctx.doc.layout.pages().map(|p| (p.id.as_str(), p)).collect::<HashMap<_, _>>();
        for s in ctx.doc.design.sections.iter().skip(1) {
            let Some(&p) = page_at.get(s.page_start.as_str()).filter(|p| p.index >= 0) else { continue };
            if let Some(share) = self.shares.first(p.index)
                && self.shares.all.first().is_some_and(|s| s.page != p.index)
            {
                let at = self.shares.paragraph(share.from) - 1;
                self.put(
                    Position::At(at),
                    p.index,
                    vec![Chunk::block(":::pagebreak"), Chunk::block(setup::directive(&mut ctx.rep, s))],
                );
                ctx.rep.add("sectionInsideStory",Warning,"A section that starts inside the main story restarts the page numbering at the paragraph the page geometry suggests",Some(&format!("page {}",p.name)));
            } else {
                self.sections.push_back((p.index, s))
            }
        }
    }
    fn section(&mut self, ctx: &mut Context<'a>, page: isize, out: &mut Vec<Chunk>) {
        while let Some(&(i, s)) = self.sections.front()
            && i <= page
        {
            self.sections.pop_front();
            out.push(Chunk::br(":::pagebreak"));
            out.push(Chunk::block(setup::directive(&mut ctx.rep, s)))
        }
    }
    pub fn bookmarks(&mut self, ctx: &mut Context<'a>) {
        let doc = &ctx.doc.design;
        let Some(main) = self.main else { return };
        if doc.bookmarks.is_empty() || ctx.looks.all.iter().any(|l| l.paragraphs > 0 && l.role == Role::Heading(1)) {
            return;
        }
        let paras =
            main.paragraphs.iter().enumerate().map(|(i, p)| (from_ref(p), i as isize)).collect::<HashMap<_, _>>();
        let mut starts = BTreeMap::new();
        for b in doc.bookmarks.iter().take(2000) {
            let Some(d) = doc.destinations.get(&b.destination) else { continue };
            let title = flat(&b.name);
            if title.is_empty() {
                continue;
            }
            let at = match d.kind {
                DestinationKind::Text | DestinationKind::Paragraph => {
                    ctx.destinations.get(d.id.as_str()).and_then(|&p| paras.get(&from_ref(p))).copied()
                }
                DestinationKind::Page => d
                    .page
                    .as_deref()
                    .and_then(|s| ctx.page(s))
                    .and_then(|p| self.shares.first(p.index))
                    .map(|s| self.shares.paragraph(s.from)),
                _ => None,
            };
            if let Some(at) = at {
                starts.entry(at).or_insert((prefix(&title, 200).to_owned(), d.kind == DestinationKind::Page));
            }
        }
        for (at, (title, estimated)) in starts {
            let msg = if estimated { format!("{title} (by page)") } else { title.clone() };
            self.insert.entry(at - 1).or_default().push(Chunk { chapter: Some(title), ..Chunk::br("") });
            ctx.rep.add("bookmarkChapters",Info,"The document has no heading style: its bookmarks cut the book into chapters and name them (a bookmark on a page starts its chapter at the paragraph the page geometry suggests); no title is typed into the text",Some(&msg))
        }
    }
    pub fn chapters(mut self, ctx: &mut Context<'a>) -> Result<Vec<Chapter>> {
        let mut all = Vec::new();
        let key = |f: &Part| (f.page, Reverse(f.lead));
        self.front.sort_by_key(key);
        self.back.sort_by_key(key);
        let mut last = -1;
        for f in std::mem::take(&mut self.front) {
            self.section(ctx, f.page, &mut all);
            if last >= 0 && last != f.page && !all.is_empty() {
                all.push(Chunk::br(":::pagebreak"))
            }
            all.extend(f.chunks);
            last = f.page;
        }
        if let Some(t) = self.main {
            self.section(ctx, self.shares.all.first().map_or_else(|| first_page(t), |s| s.page), &mut all);
            all.extend(self.emit(ctx, t, Target::Flow)?)
        }
        for b in std::mem::take(&mut self.back) {
            self.section(ctx, b.page, &mut all);
            all.extend(b.chunks)
        }
        self.section(ctx, isize::MAX, &mut all);
        for (&key, id) in &ctx.page_anchor {
            if !self.used.contains(id) {
                let name = ctx.page(key).map(|p| p.name.as_str()).unwrap_or(id);
                ctx.rep.add(
                    "pageLinkTarget",
                    Warning,
                    "A link points at a page no story starts on; in a flowing book the link leads nowhere",
                    Some(name),
                )
            }
        }
        let mut chapters = Chapters::default();
        for c in all {
            if let Some(title) = c.chapter {
                chapters.flush(ctx.doc);
                chapters.title = Some(title);
                continue;
            }
            if c.kind == Kind::Heading && c.level == 1 {
                let before = chapters
                    .current
                    .iter()
                    .rposition(|c| c.kind != Kind::Break && !c.text.starts_with(":::numbering"))
                    .map_or(0, |i| i + 1);
                let lead = chapters.current.split_off(before);
                chapters.flush(ctx.doc);
                chapters.current = lead;
                chapters.title = Some(c.title.clone());
            }
            chapters.current.push(c)
        }
        chapters.flush(ctx.doc);
        Ok(chapters.all)
    }
}
#[derive(Default)]
struct Chapters {
    all: Vec<Chapter>,
    current: Vec<Chunk>,
    title: Option<String>,
}
impl Chapters {
    fn flush(&mut self, doc: &Document) {
        if self.current.iter().any(|c| c.kind != Kind::Break) {
            let title = self
                .title
                .as_ref()
                .filter(|s| !s.is_empty())
                .or_else(|| doc.title.as_ref().filter(|s| !s.is_empty()))
                .or_else(|| doc.design.name.as_ref().filter(|s| !s.is_empty()))
                .cloned()
                .unwrap_or_else(|| format!("Chapter {}", self.all.len() + 1));
            self.all.push(Chapter { title, markdown: join(&self.current) + "\n" });
        } else if !self.current.is_empty()
            && let Some(chapter) = self.all.last_mut()
        {
            chapter.markdown.push('\n');
            chapter.markdown.push_str(&join(&self.current));
            chapter.markdown.push('\n');
        }
        self.title = None;
        self.current.clear()
    }
}
