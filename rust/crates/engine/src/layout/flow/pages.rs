//! The sheet stream and ordinary flow share folios, page construction,
//! heading state and furniture. Retain the actual page sent to the
//! application so pagination never builds or delivers it a second time.
use super::{
    Column, Composer, Content, Control, Error, Fragment, Item, Job, Page, PageRole, Plan, Result, Role, fixed::Sheet,
    furniture,
};
use crate::PageStyle;
use std::sync::Arc;

pub(in crate::layout) struct Pages {
    pub(super) ready: Vec<Arc<Page>>,
    pub(super) heading: furniture::RunningChapter,
    /// The chapter in force where the page before ended.
    before: furniture::RunningChapter,
    words: furniture::marks::Marks,
    pub(super) number_at: i64,
    pub(super) format: Arc<str>,
    is_decimal: bool,
    cache: furniture::Cache,
    numbers: Option<super::numbers::Numbers>,
    /// What the paper gives to each page.
    pub(super) leaves: super::leaves::Leaves,
    /// Remarks on the furniture, in page order.
    pub(super) findings: Vec<crate::Diagnostic>,
}

impl Pages {
    pub(in crate::layout) fn new(plan: &Plan<'_>) -> Self {
        let style = &plan.styles.page;
        let start = &plan.styles.start;
        let mut number_at = start.number.unwrap_or(style.first_number);
        let numbering = start.format.as_deref().and_then(|f| crate::parse_number_format(f, &plan.styles.locale));
        let numbering = numbering.unwrap_or(&style.numbering);
        // The first page of a journal article can continue a volume's folios.
        // An authored start, the historical pin and page directives take precedence.
        if start.number.is_none()
            && number_at == 1
            && plan.styles.settings["page"]["pageNumbering"]["fromArticle"] != false
            && let Some(chapter) = plan.chapters.first()
        {
            let value = &chapter.front.metadata["article"]["fpage"];
            let number = value.as_i64().or_else(|| {
                let digits = value.as_str()?.trim();
                digits.bytes().all(|b| b.is_ascii_digit()).then(|| digits.parse::<i64>().ok()).flatten()
            });
            if let Some(n) = number.filter(|n| (1..=9_007_199_254_740_991).contains(n)) {
                number_at = n
            }
        }

        Self {
            ready: vec![],
            heading: furniture::RunningChapter::default(),
            before: furniture::RunningChapter::default(),
            words: furniture::marks::Marks::new(plan),
            number_at,
            format: plan.styles.numerals.style(numbering).into(),
            is_decimal: numbering == "decimal",
            cache: furniture::Cache::default(),
            numbers: super::numbers::Numbers::new(plan),
            leaves: Default::default(),
            findings: Vec::new(),
        }
    }

    /// Go on after `last`, in the chapter in force there.
    pub(super) fn follow(&mut self, last: &Page, heading: furniture::RunningChapter, styles: &crate::Styles) {
        self.number_at = last.number.saturating_add(1);
        self.format = last.number_format.clone();
        self.is_decimal = *self.format == *styles.numerals.style("decimal");
        self.before = heading.clone();
        self.heading = heading;
    }

    pub(super) fn change(&mut self, change: &super::Numbering, digits: crate::DigitSystem) {
        if let Some(start) = change.start {
            self.number_at = start
        }
        if let Some(series) = change.format {
            self.format = digits.style(series).into();
            self.is_decimal = series == "decimal";
        }
    }

    pub(in crate::layout) fn offer(
        &mut self,
        plan: &Plan<'_>,
        worker: &mut Composer,
        list: &[Item],
        job: &mut Job<'_>,
    ) -> Result<()> {
        // Exactly one sheet per item, starting at book offset zero.
        // Loose text, breaks, numbering changes, spreads and continuations
        // close the prefix. They require the ordinary placement pass.
        let index = self.ready.len();
        if list.len() != index + 1 || super::leaves::waits(plan) {
            return Ok(());
        }
        let Content::Control(Control::Sheets(set)) = &list[index].content else { return Ok(()) };
        let [leaf] = set.pages.as_slice() else { return Ok(()) };
        if set.spread || leaf.has_pending_marks() {
            return Ok(());
        }
        if index >= plan.max_pages {
            return Err(Error::Limit("pages"));
        }
        let mut page = self.sheet(leaf);
        crate::layout::sections::apply(plan, &mut page);
        if !plan.outline.parts.is_empty()
            && page.fragments.iter().any(|f| f.contents_entry().is_some_and(|e| e.level == 0))
        {
            return Ok(());
        }
        let role = plan.design_role(&page);
        if [true, false].into_iter().any(|header| {
            furniture::slots(plan.styles, &page, header, role).any(|s| furniture::needs_total(s.definition))
        }) || leaf.info.backdrop.as_ref().is_some_and(|b| {
            crate::style::array(&b.template.settings()["decoration"]["elements"]).iter().any(furniture::needs_total)
        }) {
            return Ok(());
        }
        self.deliver(plan, worker, page, None, job)
    }
    pub(super) fn build(&self, style: &PageStyle, columns: Arc<[Column]>, fragments: Arc<[Fragment]>) -> Page {
        let mut page =
            Self::body(style, self.ready.len(), self.number_at, &self.format, self.is_decimal, columns, fragments);
        page.section = self.ready.last().and_then(|p| p.section.clone());
        page
    }

    pub(super) fn body(
        style: &PageStyle,
        index: usize,
        number: i64,
        format: &Arc<str>,
        is_decimal: bool,
        columns: Arc<[Column]>,
        fragments: Arc<[Fragment]>,
    ) -> Page {
        Page {
            index,
            number,
            label: if is_decimal && number == 0 { "".into() } else { crate::format_numeral(number, format).into() },
            number_format: format.clone(),
            role: PageRole::Body,
            blank_reason: None,
            part: None,
            part_band: None,
            heading_bands: Arc::default(),
            section: None,
            composed: None,
            bounds: style.sheet(),
            trim: style.trim(),
            bleed: style.bleed(),
            die_cut: None,
            plates: Arc::default(),
            paper: None,
            cut_lines: style.cut_lines.clone(),
            writing: style.writing,
            content: style.content_area(index),
            background: style.background,
            columns,
            fragments,
            note_areas: Arc::default(),
            decorations: Arc::default(),
            decoration_sources: Arc::default(),
            running: Arc::default(),
            running_font_issues: Arc::default(),
        }
    }

    /// The same sheet at the end of these, before its furniture is drawn.
    pub(super) fn renumber(&self, page: Page) -> Page {
        Page {
            index: self.ready.len(),
            number: self.number_at,
            label: if self.is_decimal && self.number_at == 0 {
                "".into()
            } else {
                crate::format_numeral(self.number_at, &self.format).into()
            },
            decorations: Arc::default(),
            decoration_sources: Arc::default(),
            running: Arc::default(),
            running_font_issues: Arc::default(),
            ..page
        }
    }

    pub(super) fn sheet(&self, leaf: &Sheet) -> Page {
        self.compose_sheet(leaf, leaf.info.clone())
    }
    pub(super) fn compose_sheet(&self, leaf: &Sheet, info: Arc<crate::ComposedPage>) -> Page {
        let mut page = self.build(&leaf.style, leaf.columns.clone(), leaf.fragments.clone());
        page.composed = Some(info);
        page.stamp_label();
        page
    }

    pub(super) fn deliver(
        &mut self,
        plan: &Plan<'_>,
        worker: &mut Composer,
        mut page: Page,
        total: Option<usize>,
        job: &mut Job<'_>,
    ) -> Result<()> {
        if page.composed.is_some()
            && let Some(chapter) = page
                .fragments
                .iter()
                .rev()
                .filter(|f| matches!(f.role, Role::Heading(1)))
                .find_map(|f| plan.outline.chapters.get(&f.block))
        {
            self.heading = chapter.clone();
        }
        self.leaves.stamp(&mut page);
        let fold = super::fixed::fold(plan.styles, &page);
        crate::layout::labels::set(plan, worker, &mut page, fold)?;
        // A parity blank has no body but still belongs to the master.
        let design = furniture::Design::page(plan, &page);
        let before = std::mem::take(&mut self.before);
        let words = self.words.page(&page);
        let heading = furniture::Heading {
            words: &words,
            chapter: &self.heading,
            top: opening(plan, &page).unwrap_or(if page.blank_reason.is_some() { &self.heading } else { &before }),
        };
        Self::decorate(&mut self.cache, &design, worker, &mut page, heading, total.unwrap_or_default())?;
        self.findings.append(&mut self.cache.issues);
        crate::layout::parts::verso(plan, worker, &mut page, &self.heading, total.unwrap_or_default())?;
        if let Some(numbers) = &mut self.numbers {
            numbers.page(plan, worker, &mut page, &mut self.findings)?;
        }
        self.leaves.lift(page.index, self.cache.cuts.drain(..));
        let index = page.index;
        if self.leaves.waits {
            self.ready.push(Arc::new(page));
            let style = &plan.styles.page;
            if !style.recto(index) || total == Some(index + 1) {
                for page in &mut self.ready[(style.leaf(index) * 2).saturating_sub(style.before)..] {
                    self.leaves.finish(Arc::make_mut(page));
                    job.page(page, total)?;
                }
            }
        } else {
            job.page(&page, total)?;
            self.ready.push(Arc::new(page));
        }
        self.number_at = self.number_at.saturating_add(1);
        self.before = self.heading.clone();
        Ok(())
    }

    pub(super) fn decorate(
        cache: &mut furniture::Cache,
        design: &furniture::Design<'_>,
        worker: &mut Composer,
        page: &mut Page,
        heading: furniture::Heading<'_>,
        total: usize,
    ) -> Result<()> {
        cache.loose.clear();
        let mut pieces = cache.compose(design, worker, page, heading, total)?;
        if let Some(sheet) = &mut page.composed {
            let old = |e: &crate::ReflowEvent| matches!(e.change, crate::ReflowChange::Unconnected);
            if !cache.loose.is_empty() || sheet.log.iter().any(old) {
                let sheet = Arc::make_mut(sheet);
                let kept = sheet.log.iter().filter(|e| !old(e)).cloned();
                sheet.log = kept.chain(cache.loose.drain(..)).collect();
            }
        }
        if let Some(band) = &page.part_band {
            use crate::vdt::{Decoration, DecorationSource, PartContent};
            let axes = page.fragments[band.fragment].transform;
            for e in band.elements.iter() {
                let piece = match &e.content {
                    PartContent::Box(color) | PartContent::Rule(color) if color.a > 0 => {
                        Decoration::Fill(axes.bounds(e.bounds), *color)
                    }
                    PartContent::Image(image) => {
                        let mut image = (**image).clone();
                        image.bounds = axes.bounds(image.bounds);
                        Decoration::Image(image)
                    }
                    _ => continue,
                };
                pieces.push((piece, DecorationSource::Part(e.id.clone())));
            }
        }
        for f in page.fragments.iter() {
            for line in f.callout.iter().flat_map(|c| c.onward.iter()) {
                let line = line.relocated(f.transform.bounds(line.bounds));
                pieces.push((crate::vdt::Decoration::Text(line), crate::vdt::DecorationSource::Onward));
            }
        }
        for area in page.note_areas.iter() {
            if let Some((rect, color)) = area.rule {
                pieces.push((crate::vdt::Decoration::Fill(rect, color), crate::vdt::DecorationSource::NoteRule));
            }
        }
        let (items, sources): (Vec<_>, Vec<_>) = pieces.into_iter().unzip();
        page.decorations = items.into();
        page.decoration_sources = sources.into();
        Ok(())
    }
}

/// The chapter whose title is the first thing on a page. On a composed page
/// only the titles count, in the order of its frames.
fn opening<'a>(plan: &'a Plan<'_>, page: &Page) -> Option<&'a furniture::RunningChapter> {
    let composed = page.composed.is_some();
    let title = |f: &&Fragment| matches!(f.role, Role::Heading(_));
    let first = page.fragments.iter().find(|f| if composed { title(f) } else { !f.floating })?;
    matches!(first.role, Role::Heading(1)).then(|| plan.outline.chapters.get(&first.block)).flatten()
}
