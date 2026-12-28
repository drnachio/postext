//! Fixed pages participate in the same folio stream and paragraph cache
//! as flowing content. A frame's measure is known before shaping. The
//! paginator reserves all sheets a story needs, including empty spreads.
mod comic;
mod design;
pub(in crate::layout) mod exclusions;
mod fit;
mod groups;
mod marks;
mod panels;
mod pictures;
pub(in crate::layout) mod remake;
mod remedies;
mod retained;
mod routes;
mod trials;
use super::{Content, Control, Geometry, Item, Job, Plan};
use crate::{
    BlockId, Column, Diagnostic, Error, Fragment, PageStyle, Result,
    composed::{PagePlan, PageSource, Side},
    layout::{
        headings::{Entry, Kept},
        scopes::{Local, Palette},
    },
    vdt::ComposedPage,
};
pub(in crate::layout) use design::Format;
pub(crate) use retained::SheetPlan;
pub(in crate::layout) use routes::Routes;
use std::collections::BTreeMap;
use std::sync::Arc;
pub(in crate::layout) use trials::Trials;
pub(super) use trials::{Cut, rest, tail};

/// Where the sheet of a spread folds, on one of its pages.
pub(super) fn fold(styles: &crate::Styles, page: &crate::Page) -> Option<crate::layout::labels::Fold> {
    let info = page.composed.as_ref()?;
    let half = info.half?;
    let style = &styles.page;
    let template = styles.templates().resolve(&info.template, Side::Base)?;
    let band = crate::style::dim(&template.settings()["gutter"], style.dpi, styles.body.text.size, 0.).max(0.);
    let leftward = style.mirrored_flow || style.writing == crate::WritingMode::VerticalRl;
    let second = (half == 1) != design::reverse_sides(style);
    let at = if second == leftward { page.trim.right() } else { page.trim.x };
    Some(crate::layout::labels::Fold { at, band, leftward })
}

// The physical owner is known only after flow has inserted parity
// blanks and resolved facing sheets. Reuse the public frame extent,
// including its original chapter when a story has jumped across files.
pub(in crate::layout) fn check_overflows(
    pages: &[Arc<crate::Page>],
    doc: &crate::Document,
    chapters: &[Arc<crate::ParsedChapter>],
    limit: usize,
    dpi: f64,
    out: &mut Vec<Diagnostic>,
) {
    let span = |sheet: &ComposedPage, k: usize, page: &crate::Page| {
        sheet.frame_span(k, &page.fragments, doc, |id| chapters.get(id.chapter)?.range(id.index))
    };
    // A frame that does not find the page it names is known now, with the
    // text that it holds.
    let mut senders = pages.iter().filter_map(|p| Some((p, p.composed.as_ref()?))).flat_map(|(page, sheet)| {
        let sending = sheet.frames.iter().enumerate().filter(|(_, f)| f.continues_to.is_some() && f.facing.is_none());
        sending.map(move |(k, frame)| (page, sheet, k, frame))
    });
    for issue in out.iter_mut().filter(|d| d.code == "continueTargetMissing") {
        let Some(chapter) = issue.source.map(|s| s.chapter) else { continue };
        let detail = |key: &str| issue.details.as_ref().and_then(|d| d.get(key));
        let (name, index) = (detail("frame").cloned(), detail("fenceIndex").cloned());
        let own = |sheet: &ComposedPage, frame: &crate::ComposedFrame| {
            sheet.first.chapter == chapter
                && index.as_ref().is_some_and(|v| *v == sheet.index)
                && name.as_ref().is_some_and(|v| *v == *frame.name)
        };
        if let Some((page, sheet, k, _)) = senders.find(|(_, sheet, _, frame)| own(sheet, frame)) {
            issue.page = Some(page.index);
            issue.source = span(sheet, k, page).or(issue.source);
        }
    }
    for page in pages {
        let Some(sheet) = &page.composed else { continue };
        for frame in sheet.frames.iter().filter(|f| f.contour_wrap) {
            for part in &page.fragments[frame.fragments.clone()] {
                if let Some(crate::vdt::Object::Image(img)) = part.object.as_deref()
                    && let Some(resource) = doc.resource(&img.id)
                    && !exclusions::contour::known(resource.metadata())
                {
                    let mut issue = Diagnostic::warning(
                        "textWrap",
                        format!("noContour for image {} in frame {}", img.id, frame.name),
                    );
                    issue = issue.with("reason", "noContour").with("resourceId", img.id.as_ref());
                    issue.page = Some(page.index);
                    issue.source = chapters.get(part.block.chapter).and_then(|c| c.range(part.block.index));
                    out.push(issue);
                }
            }
        }
        for &k in &sheet.overflows {
            let frame = &sheet.frames[k];
            let receiving = frame.continued_from.is_some() || (sheet.modules.is_some() && frame.fence.is_some());
            let code =
                if sheet.continuation == limit && receiving { "frameContinuationLimit" } else { "frame-overflow" };
            let mut message = format!("{} exceeds its frame by {:.3} px", frame.name, frame.overflow);
            if code == "frameContinuationLimit" {
                message.push_str(&format!(" after {limit} continuations"));
            }
            let mut warning = Diagnostic::warning(code, message);
            if code == "frameContinuationLimit" {
                warning = warning
                    .with("template", sheet.template.as_ref())
                    .with("frame", frame.name.as_ref())
                    .with("fenceIndex", sheet.index)
                    .with("pages", limit)
                    .with("overflowMm", (frame.overflow / dpi * 254.).round() / 10.)
                    .with("configPath", frame.config_path.as_ref());
            }
            warning.page = Some(page.index);
            warning.source = span(sheet, k, page);
            out.push(warning);
        }
    }
}

pub(in crate::layout) struct Prepared {
    source: PageSource,
    modules: Option<Arc<crate::vdt::ModuleDirectory>>,
    plan: PagePlan,
    chapter: usize,
    page: PageStyle,
    at: usize,
    formats: Vec<Format>,
    owners: Vec<Option<usize>>,
    obstacles: Vec<exclusions::Obstacle>,
    pictures: Vec<usize>,
    blank_text: BTreeMap<usize, [BlockId; 2]>,
    received: BTreeMap<usize, routes::Origin>,
    pub start: usize,
    colours: Option<Local>,
    /// The cells of a comic, instead of the frames of a design.
    comic: Option<Box<comic::Cells>>,
    /// Taken instead of the design of its name on the sheets that go on.
    onward: Option<Arc<crate::composed::Template>>,
    // The section and the colours of its place, without those of a template.
    place: (Option<usize>, Palette),
    /// What it takes to go through its text again.
    pub opening: Option<remake::Opening>,
}

pub(in crate::layout) struct Set {
    pub spread: bool,
    pub(super) pages: Vec<Sheet>,
}

pub(super) struct Sheet {
    pub info: Arc<ComposedPage>,
    pending: Box<[marks::Pending]>,
    pub style: PageStyle,
    pub fragments: Arc<[Fragment]>,
    pub columns: Arc<[Column]>,
    /// The titles with a design, by fragment.
    titles: Box<[Kept]>,
}

impl Sheet {
    pub fn titles(&self) -> Vec<Entry<'_>> {
        self.titles.iter().map(Kept::entry).collect()
    }
}

impl Set {
    /// Whether a title of its text prints the number of pages.
    pub fn counts_pages(&self) -> bool {
        self.pages.iter().flat_map(|s| s.titles.iter()).any(|t| t.entry().prepared.depends_on_total)
    }
}

impl Prepared {
    fn module_sources(
        design: &crate::composed::Template,
        source: &PageSource,
        chapter: usize,
    ) -> Option<Arc<crate::vdt::ModuleDirectory>> {
        let records = design.settings()["modules"].as_array()?;
        let by_name = source.modules.iter().map(|m| (m.instance.name.as_str(), m)).collect::<BTreeMap<_, _>>();
        let definitions = records
            .iter()
            .filter_map(|record| {
                let name = record["name"].as_str()?;
                let m = by_name.get(name)?;
                let fence = &m.instance.fence;
                let base = fence.range.start.utf16;
                let mut attrs = fence.attrs.clone();
                attrs.remove("name");
                attrs.remove("template");
                let sources = fence
                    .sources
                    .iter()
                    .filter(|(k, _)| attrs.contains_key(*k))
                    .map(|(k, r)| (k.clone(), r.start.utf16 - base..r.end.utf16 - base))
                    .collect();
                Some(crate::vdt::ComposedModule {
                    name: name.into(),
                    template: fence.template().into(),
                    config_path: record["configPath"].as_str().unwrap_or_default().into(),
                    first: BlockId { chapter, index: m.blocks.start },
                    last: BlockId { chapter, index: m.blocks.end.saturating_sub(1) },
                    attrs: Arc::new(attrs),
                    sources: Arc::new(sources),
                    rect: None,
                    flow_rect: None,
                })
            })
            .collect();
        Some(Arc::new(crate::vdt::ModuleDirectory::new(definitions)))
    }

    /// The same page to be laid out again, with another design.
    fn again(&self, template: Arc<crate::composed::Template>, formats: Vec<Format>) -> Self {
        Self {
            source: self.source.clone(),
            modules: self.modules.clone(),
            plan: PagePlan { template, ..self.plan.clone() },
            chapter: self.chapter,
            page: self.page.clone(),
            at: self.at,
            formats,
            owners: self.owners.clone(),
            obstacles: vec![],
            pictures: self.pictures.clone(),
            blank_text: self.blank_text.clone(),
            received: self.received.clone(),
            start: self.start,
            colours: self.colours.clone(),
            comic: None,
            onward: None,
            place: self.place.clone(),
            opening: self.opening.clone(),
        }
    }

    /// The styles of its text and its frames, when it has colours of its own.
    pub fn colours(&self) -> Option<&Local> {
        self.colours.as_ref()
    }
    pub fn closes(&self, index: usize) -> bool {
        self.comic.is_none() && index + 1 == self.source.blocks.end
    }
    pub fn note_width(&self) -> f64 {
        self.page.writing.measure(self.page.content_area(self.at))
    }

    pub fn opening_heading(&self, index: usize) -> Option<usize> {
        let story = self.owners.get(index.checked_sub(self.source.blocks.start)?)?.as_ref()?;
        self.plan.stories[*story].cap_heading
    }
    /// Whether nothing of the story of a block is printed before it.
    pub fn opens_story(&self, chapter: &crate::ParsedChapter, index: usize) -> bool {
        let story = || self.owners.get(index.checked_sub(self.source.blocks.start)?)?.as_ref();
        let Some(&story) = story() else { return false };
        let before = self.plan.stories[story].indices.iter().take_while(|&&i| i != index);
        before.filter_map(|&i| chapter.block(i)).all(|b| {
            matches!(b.kind, crate::BlockKind::Begin(_) | crate::BlockKind::End(_) | crate::BlockKind::Directive(_))
        })
    }
    pub fn format(&self, index: usize) -> Option<&Format> {
        let story = self.owners.get(index.checked_sub(self.source.blocks.start)?)?.as_ref()?;
        let key = &self.plan.stories[*story].head;
        self.formats.get(self.plan.template.frame_index(key)?)
    }
    /// The look that the fence of a story names.
    fn named_look<'a>(source: &'a PageSource, story: &crate::composed::Story) -> Option<&'a str> {
        let fence = source.frames.iter().find(|f| Some(f.block) == story.fence)?;
        fence.fence.attrs.get("look").map(|s| s.trim()).filter(|s| !s.is_empty())
    }
    /// The template of the side it falls on, and that side.
    fn variant(
        plan: &Plan<'_>,
        first: BlockId,
        source: &PageSource,
        assignment: &mut PagePlan,
    ) -> Result<(usize, Side)> {
        let at = plan.positions.get(&first).copied().unwrap_or(source.index);
        let catalog = plan.styles.templates();
        let mut side = Side::Base;
        if !assignment.template.spread() && catalog.has_variants(source.fence.template()) {
            side = if plan.styles.page.recto(at) { Side::Recto } else { Side::Verso };
            if let Some(template) = catalog.for_page(source, side)? {
                assignment.template = template;
            }
        }
        // Facing pages start on the verso. The flow paginator inserts
        // a blank recto when this is the first sheet in a book.
        Ok((if assignment.template.spread() { plan.styles.page.spread_from(at) } else { at }, side))
    }
    fn design<'a>(
        styles: &crate::Styles,
        template: &crate::composed::Template,
        at: usize,
        heads: impl Iterator<Item = (&'a str, Option<&'a str>)>,
        carried: impl Fn(usize) -> Option<(usize, f64)>,
    ) -> Result<(PageStyle, Vec<Format>)> {
        let page = design::page_style(styles, template);
        page.validate()?;
        let boxes = design::boxes(&page, template, at, styles.body.text.size, &groups::Sizing::default()).rects;
        // Only a standalone frame wraps its story in a columns group.
        // A linked chain uses the full width of each successive frame.
        let mut linked = vec![false; boxes.len()];
        // Every frame of a story has the look that its fence names.
        let mut looks = vec![None; boxes.len()];
        let columns = template.frames().iter().any(|f| f["columns"].as_f64().is_some_and(|n| n > 1.));
        for (head, look) in heads.filter(|(_, look)| columns || look.is_some()) {
            let chain = template.chain(head);
            for &k in &chain {
                linked[k] |= columns && chain.len() > 1;
                looks[k] = look;
            }
        }
        let mut formats = template
            .frames()
            .iter()
            .zip(boxes)
            .zip(linked.into_iter().zip(looks))
            .enumerate()
            .map(|(k, ((f, r), (linked, look)))| {
                let mut format = Format::read(styles, f, look, r, linked)?;
                // Standalone frame columns belong to the story wrapper.
                // A continued story retains the original count and gap.
                if let Some((count, gap)) = carried(k) {
                    format.count = count;
                    format.gap = gap;
                    format.measure = format.body.writing.measure(format.column(r, 0)).max(1.);
                }
                Ok(format)
            })
            .collect::<Result<Vec<_>>>()?;
        for k in 0..formats.len() {
            let f = &template.frames()[k];
            let next = match f["next"].as_str() {
                Some(name) => template.frame_index(name),
                None => (f["overflow"]["continueIn"] == "next-page")
                    .then(|| f["name"].as_str().and_then(|name| template.containing_chain(name).first().copied()))
                    .flatten(),
            };
            let named = template.settings()["overflowTemplate"].is_string();
            let sends = f["overflow"]["continueIn"].as_str().is_some_and(|rule| named || rule != "next-page");
            formats[k].onward = next.is_some() || sends;
            formats[k].even = next.is_some_and(|n| (formats[n].measure - formats[k].measure).abs() < 1e-8);
        }
        Ok((page, formats))
    }
    fn new(
        plan: &Plan<'_>,
        chapter: usize,
        source: PageSource,
        mut assignment: PagePlan,
        place: (Option<&Palette>, Option<&crate::HeadingSection>),
    ) -> Result<Self> {
        let first = BlockId { chapter, index: source.blocks.start };
        let (at, side) = Self::variant(plan, first, &source, &mut assignment)?;
        let own =
            [assignment.template.settings()["palette"].as_str(), source.fence.attrs.get("palette").map(String::as_str)];
        let place = plan.scopes.place(chapter, place);
        let colours = Some(plan.scopes.sheet(plan.doc, chapter, &place, own)?).filter(|local| local.recoloured);
        // The colours that the template itself names are linked as well.
        if let Some(local) = &colours
            && let Some(template) = local.design.templates().for_page(&source, side)?
        {
            assignment.template = template;
        }
        let (page, formats) = Self::design(
            colours.as_ref().map_or(plan.styles, |local| &local.design),
            &assignment.template,
            at,
            assignment.stories.iter().map(|s| (s.head.as_str(), Self::named_look(&source, s))),
            |_| None,
        )?;
        let mut owners = vec![None; source.blocks.len()];
        for (i, story) in assignment.stories.iter().enumerate() {
            for &k in &story.indices {
                owners[k - source.blocks.start] = Some(i);
            }
        }
        let modules = Self::module_sources(&assignment.template, &source, chapter);
        Ok(Self {
            source,
            modules,
            plan: assignment,
            chapter,
            page,
            at,
            formats,
            owners,
            obstacles: vec![],
            pictures: vec![],
            blank_text: BTreeMap::new(),
            received: BTreeMap::new(),
            start: 0,
            colours,
            comic: None,
            onward: None,
            place,
            opening: None,
        })
    }

    pub fn finish(
        mut self,
        plan: &Plan<'_>,
        list: &mut Vec<Item>,
        diagnostics: &mut Vec<Diagnostic>,
        job: &Job<'_>,
        mut trials: Trials<'_, '_>,
    ) -> Result<()> {
        let start = BlockId { chapter: self.chapter, index: self.source.blocks.start };
        let close = BlockId { chapter: self.chapter, index: self.source.blocks.end - 1 };
        let mut stories = (0..self.plan.stories.len()).map(|_| vec![]).collect::<Vec<Vec<Item>>>();
        let mut loose = vec![];
        for item in list.drain(self.start..) {
            let owner = item.id.index.checked_sub(start.index).and_then(|k| self.owners.get(k)).copied().flatten();
            if let Some(i) = owner
                && self.plan.template.frame(&self.plan.stories[i].head).is_some()
            {
                stories[i].push(item);
            } else {
                loose.push(item);
            }
        }
        for story in &mut stories {
            // Content of a linked frame can precede its chain head in
            // the source. Preserve the plan's chain ordering.
            if let Some(first) = story.first()
                && let Some(i) = self.owners[first.id.index - start.index]
            {
                let indices = &self.plan.stories[i].indices;
                if !indices.is_sorted() {
                    let order = indices.iter().enumerate().map(|(i, k)| (*k, i)).collect::<BTreeMap<_, _>>();
                    story.sort_by_key(|item| order.get(&item.id.index).copied().unwrap_or(usize::MAX));
                }
            }
        }
        trials.receive(start, &mut self, &mut stories, job)?;
        for (s, story) in stories.iter_mut().enumerate() {
            let k = self.plan.template.frame_index(&self.plan.stories[s].head);
            let titled = k.is_some_and(|k| self.formats[k].title_depth() > 0.);
            fit::lead(story, titled);
            if story.is_empty() {
                // A whitespace-only manuscript paragraph owns a range
                // even without a line. A query (e.g. empty contents)
                // that generated no matching rows has no such range.
                let mut authored = self.plan.stories[s]
                    .indices
                    .iter()
                    .copied()
                    .filter(|&i| {
                        plan.chapters[self.chapter].block(i).is_some_and(|b| {
                            b.kind == crate::BlockKind::Paragraph
                                && !b.text.value.is_empty()
                                && b.text
                                    .value
                                    .chars()
                                    .all(|c| matches!(c, ' ' | '\t'..='\r' | '\u{feff}' | '\u{2028}' | '\u{2029}'))
                        })
                    })
                    .map(|index| BlockId { chapter: self.chapter, index });
                if let Some(first) = authored.next() {
                    self.blank_text.insert(s, [first, authored.next_back().unwrap_or(first)]);
                }
            }
            if story.iter().any(pictures::pictured) {
                self.pictures.push(s);
            }
        }
        let geometry = Geometry {
            start: 0,
            chapters: plan.chapters,
            exercises: Some(plan.exercises),
            rows: super::RowOrigin::Frame,
            styles: plan.styles,
            max_pages: plan.max_pages,
            levers: &super::stretch::NONE,
            joint: super::Joint::WHOLE,
            left: None,
        };
        if !stories.iter().flatten().all(remake::supple) {
            trials.sheet = Some(Box::new(self.again(self.plan.template.clone(), self.formats.clone())));
        }
        let before = remedies::Before::new(&self, &stories);
        let mut sheets = fit::place(&mut self, &geometry, &mut stories, diagnostics, job, &mut trials)?;
        if sheets.pages.iter().any(|s| !s.info.overflows.is_empty()) {
            remedies::note(&mut sheets, &self, (before, &stories), &geometry, job, &mut trials)?;
        }
        if let Some(originals) = trials.originals.take() {
            originals.restore(&mut stories);
        }
        trials.dispatch(&mut stories, &mut self.plan.stories);
        if loose.is_empty() && self.plan.template.pushes().is_empty() && self.obstacles.is_empty() {
            if retained::eligible(&self, &stories, &sheets, trials.work) {
                let plan = retained::Isolated::new(self, stories);
                trials.work.sheets.insert(start, SheetPlan::Isolated(Box::new(plan)));
            } else if let Some(plan) = retained::linked(&self, &stories, &sheets, trials.work, plan.styles) {
                trials.work.sheets.insert(start, plan);
            }
        }
        list.push(Item::control(start, Control::Sheets(Arc::new(sheets)), plan.styles));
        if !loose.is_empty() {
            list.append(&mut loose);
            list.push(Item::control(close, Control::PageFence, plan.styles));
        }
        Ok(())
    }
}

// Keep warnings from the chapter-wide design checks in their original
// order while admitting only one sheet into the measurement pipeline.
pub(in crate::layout) struct SourcePages<'a, I> {
    plan: &'a Plan<'a>,
    chapter: usize,
    first_unread: usize,
    pages: I,
    checks: crate::composed::SlotChecks<'a>,
    looks: Vec<&'a str>,
    before: usize,
}

pub(in crate::layout) fn prepare<'a>(
    plan: &'a Plan<'a>,
    chapter: usize,
    before: usize,
) -> Result<SourcePages<'a, impl Iterator<Item = Result<PageSource>> + 'a>> {
    let parsed = &plan.chapters[chapter];
    let input = &plan.doc.chapter(chapter).ok_or(Error::InvalidPosition)?.source;
    Ok(SourcePages {
        plan,
        chapter,
        first_unread: 0,
        pages: parsed.page_sources(input),
        checks: Default::default(),
        looks: plan.styles.templates().known_looks(),
        before,
    })
}

impl<I: Iterator<Item = Result<PageSource>>> SourcePages<'_, I> {
    /// `place` has the colours of the part and the section of the page.
    pub fn at(
        &mut self,
        index: usize,
        block: &crate::Block,
        place: (Option<&Palette>, Option<&crate::HeadingSection>),
    ) -> Result<Option<Prepared>> {
        if index < self.first_unread || !matches!(&block.kind,crate::BlockKind::Begin(s) if &**s=="composedPage") {
            return Ok(None);
        }
        let source = self.pages.next().ok_or(Error::InvalidPosition)??;
        if source.blocks.start != index {
            return Err(Error::InvalidPosition);
        }
        self.first_unread = source.blocks.end;
        let catalog = self.plan.styles.templates();
        self.checks.visit(catalog, &source, Some(&self.looks))?;
        let parsed = &self.plan.chapters[self.chapter];
        let Some(assignment) = catalog.plan(parsed, &source)? else { return Ok(None) };
        Prepared::new(self.plan, self.chapter, source, assignment, place).map(Some)
    }

    pub fn finish(self, diagnostics: &mut Vec<Diagnostic>) {
        if self.checks.slots.is_empty() && self.checks.looks.is_empty() {
            return;
        }
        let warnings = self.checks.slots.into_iter().chain(self.checks.looks).map(|issue| {
            let message = format!("{} in page template {}", issue.kind(), issue.template);
            let warning = Diagnostic::warning(issue.kind(), message).at(issue.range);
            issue.details().into_iter().fold(warning, |w, (key, value)| w.with(key, value))
        });
        diagnostics.splice(self.before..self.before, warnings);
    }
}
