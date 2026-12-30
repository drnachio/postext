//! What would make the content of a frame fit. Each change that is offered
//! was made to the template and the page laid out with it again.
use super::{Content, Format, Geometry, Item, Job, Prepared, Set, Trials, fit, trials::divides};
use crate::{
    Result, Statistics,
    composed::{Side, Template, anchor, member},
    style::{array, dim},
    vdt::{ComposedPage, FitChange, FitStep, Shortfall},
};
use serde_json::{Value, json};
use std::sync::Arc;

/// The least scale of the text that is offered.
const LEAST: f64 = 0.5;

/// The page before its content was made to fit.
pub(super) struct Before {
    template: Arc<Template>,
    at: usize,
    page: crate::PageStyle,
    formats: Vec<Format>,
    stories: Vec<Vec<Item>>,
}

impl Before {
    pub fn new(input: &Prepared, stories: &[Vec<Item>]) -> Self {
        Self {
            template: input.plan.template.clone(),
            at: input.at,
            page: input.page.clone(),
            formats: input.formats.clone(),
            stories: stories.to_vec(),
        }
    }
}

/// Notes on each sheet what its short frames went through and what would
/// make them fit.
pub(super) fn note(
    set: &mut Set,
    input: &Prepared,
    (before, stories): (Before, &[Vec<Item>]),
    geometry: &Geometry<'_>,
    job: &Job<'_>,
    trials: &mut Trials<'_, '_>,
) -> Result<()> {
    let limit = trials.plan.max_continuations;
    let mut stats = Statistics::default();
    let mut routes = super::Routes::default();
    let sheets = trials.sheets.clone();
    let mut trials = Trials::new(trials.plan, &mut routes, &mut *trials.work, &mut *trials.worker, &mut stats);
    trials.sheets = sheets;
    for n in 0..set.pages.len() {
        let info = &set.pages[n].info;
        let received = |k: usize| info.frames[k].continued_from.is_some() || info.modules.is_some();
        let short: Vec<_> =
            info.overflows.iter().copied().filter(|&k| info.continuation != limit || !received(k)).collect();
        if short.is_empty() {
            continue;
        }
        let mut found = vec![];
        for i in short {
            let mut review = Review { info, i, input, before: &before, stories, geometry, job, trials: &mut trials };
            found.extend(review.run()?);
        }
        Arc::make_mut(&mut set.pages[n].info).shortfalls = Some(found.into()).into();
    }
    Ok(())
}

struct Review<'a, 'b, 'c, 'j> {
    info: &'a ComposedPage,
    /// The short frame, on the sheet.
    i: usize,
    input: &'a Prepared,
    before: &'a Before,
    stories: &'a [Vec<Item>],
    geometry: &'a Geometry<'a>,
    job: &'a Job<'j>,
    trials: &'a mut Trials<'b, 'c>,
}

/// How a frame came out of a trial.
struct Outcome {
    scale: f64,
    divides: bool,
    /// Its text went on getting smaller until its longest word fitted.
    whole: bool,
    /// Its height, if the story goes on to another page.
    cut: Option<f64>,
}

impl Review<'_, '_, '_, '_> {
    fn design(&self) -> &Arc<Template> {
        &self.info.laid.template
    }

    fn px(&self, v: &Value) -> f64 {
        dim(v, self.input.page.dpi, self.geometry.styles.body.text.size, 0.)
    }

    fn mm(&self) -> f64 {
        self.input.page.dpi / 25.4
    }

    /// The height of a frame, along its template.
    fn height(&self, i: usize) -> f64 {
        self.input.page.page_to_flow(self.input.page.trim()).bounds(self.info.frames[i].rect).height
    }

    /// Whether a story is in it. Room and breaks alone take height too.
    fn holds(&self, i: usize) -> bool {
        let frame = &self.info.frames[i];
        !frame.fragments.is_empty()
            || self.info.names.get(&frame.name).is_some_and(|first| self.info.limits.contains_key(first))
    }

    fn story(&self, k: usize) -> Option<usize> {
        let design = self.design();
        let stories = &self.input.plan.stories;
        let name = design.frames()[k]["name"].as_str()?;
        let from = self.info.frame(name).and_then(|f| f.continued_from.as_deref()?.split_once(':'));
        let slot = from.map(|(_, from)| from.rsplit_once('~').map_or(from, |(name, _)| name));
        // One that came from another page stands in the frame of a story that
        // the page has of its own, on a sheet after it.
        let came = |(_, origin): &(&usize, &super::routes::Origin)| slot == Some(&*origin.slot);
        if self.info.continuation > 0
            && let Some((&s, _)) = self.input.received.iter().find(came)
        {
            return Some(s);
        }
        if let Some(s) = stories.iter().position(|s| design.chain(&s.head).contains(&k)) {
            return Some(s);
        }
        // The story of another template came from one of its frames.
        let first = &self.before.template;
        let sender = first.frame_index(slot?)?;
        stories.iter().position(|s| first.chain(&s.head).contains(&sender))
    }

    /// Whether its content comes from another page, and goes on as it came.
    fn received(&self, k: usize) -> bool {
        self.story(k).is_some_and(|s| self.info.continuation > 0 || self.input.received.contains_key(&s))
    }

    fn run(&mut self) -> Result<Option<Shortfall>> {
        let frame = self.info.frames[self.i].name.clone();
        let Some(k) = self.design().frame_index(&frame) else { return Ok(None) };
        let steps = self.steps(k);
        let mut changes = vec![];
        self.changes(k, &mut changes)?;
        Ok(Some(Shortfall { frame, steps, changes: changes.into() }))
    }

    /// What was tried, in the order in which it was.
    fn steps(&self, k: usize) -> Box<[FitStep]> {
        let design = self.design();
        let f = &design.frames()[k];
        let fit = &f["fit"];
        let name = f["name"].as_str().unwrap_or_default();
        let group = design
            .order()
            .iter()
            .find(|s| s.frames.contains(&k) && s.group.is_some_and(|g| design.groups()[g]["modules"] != true));
        let module = design.instances().iter().find(|m| m.frames().any(|i| i == k));
        let inner = module.and_then(|m| m.steps.iter().find(|s| s.group.is_some() && s.frames.contains(&k)));
        let group = group.or(inner);
        let settings = group.and_then(|s| Some(&design.groups()[s.group?]));
        let item = settings.and_then(|g| {
            array(&g["items"]).iter().find(|cell| array(&cell["frames"]).iter().any(|n| n.as_str() == Some(name)))
        });
        let peers: Vec<usize> = match (item, group, module) {
            (Some(cell), ..) => array(&cell["frames"]).iter().filter_map(|n| design.frame_index(n.as_str()?)).collect(),
            (_, Some(step), _) => step.frames.to_vec(),
            (.., Some(m)) => m.frames().collect(),
            _ => vec![],
        };
        // The other frames of a group take no room on a page that was added
        // for one of them.
        let stands = |i: &&usize| {
            let name = design.frames()[**i]["name"].as_str().unwrap_or_default();
            let at = self.info.frames.iter().position(|f| f.name.as_ref() == name);
            at.is_some_and(|at| self.info.continuation == 0 || self.height(at) > 0.)
        };
        let mut steps = vec![FitStep::Free];
        let leans = |(i, other): (usize, &Value)| i != k && anchor(other) == Some(name);
        if peers.iter().filter(stands).count() > 1 || design.frames().iter().enumerate().any(leans) {
            steps.push(FitStep::Push);
        }
        let holds =
            |i: usize, test: &dyn Fn(&Item) -> bool| self.story(i).is_some_and(|s| self.stories[s].iter().any(test));
        let picture = |it: &Item| fit::pictured(it, 0..fit::count(it));
        let pictures = fit["scaleImages"] != false
            && fit["imageMinScale"].as_f64().is_none_or(|v| v < 1.)
            && (holds(k, &picture) || peers.iter().any(|&i| holds(i, &picture)));
        let stack = settings.is_some_and(|g| g["kind"] != "grid")
            && group.is_some_and(|s| s.frames.iter().filter(stands).count() > 1);
        let shrink = fit["shrinkText"] != false
            && fit["minScale"].as_f64().unwrap_or(0.9) < 1.
            && holds(k, &super::remake::worded);
        // A module goes on as its track says, and a cell as its main frame.
        let track = module.map(|m| &design.groups()[m.root]).filter(|g| fit::off_page(&self.input.source, g));
        let main = item.and_then(|cell| design.frame(cell["frames"][0].as_str()?));
        let ruler = track.or(main).unwrap_or(f);
        let off = self.info.continuation < self.trials.plan.max_continuations
            && (fit::off_page(&self.input.source, ruler) || self.received(k));
        let order = [
            (pictures, FitStep::Pictures),
            (stack, FitStep::Redistribute),
            (shrink, FitStep::Text),
            (off, FitStep::Continue),
        ];
        let prefer = if track.is_some() { fit } else { &ruler["fit"] }["preferContinue"] != false;
        let order = if off && prefer { [order[1], order[3], order[0], order[2]] } else { order };
        // The text of a frame that had its turn is at its least scale. A
        // frame that got short after that was not tried.
        if shrink && self.info.frames[self.i].scale == 1. {
            return [FitStep::Free].into();
        }
        steps.extend(order.into_iter().filter(|s| s.0).map(|s| s.1));
        steps.into()
    }

    /// Lays the page with another template, and says how the frame came out
    /// if it fits.
    fn attempt(&mut self, template: Template) -> Result<Option<Outcome>> {
        // Fitting leaves the page with the design and the place of its last
        // sheet.
        let template = Arc::new(template);
        let later = !Arc::ptr_eq(self.design(), &self.before.template);
        let first = if later { self.before.template.clone() } else { template.clone() };
        let mut input = self.input.again(first, self.before.formats.clone());
        input.at = self.before.at;
        input.page = self.before.page.clone();
        input.onward = later.then_some(template);
        let mut stories = self.before.stories.clone();
        let set = self.place(&mut input, &mut stories)?;
        let Some(set) = set else { return Ok(None) };
        let name = &self.info.frames[self.i].name;
        let mut sheets = set.pages.iter().filter(|s| s.info.continuation == self.info.continuation);
        let Some(info) = sheets.find(|s| s.info.half == self.info.half).map(|s| &s.info) else {
            return Ok(Some(Outcome { scale: 1., divides: false, whole: false, cut: None }));
        };
        let Some(frame) = info.frame(name) else { return Ok(None) };
        if frame.overflow > 0.5 {
            return Ok(None);
        }
        let k = input.plan.template.frame_index(name);
        let divides = k.and_then(|k| self.story(k)).is_some_and(|s| divides(&stories[s]));
        let whole = k.is_some_and(|k| input.formats[k].whole);
        let onward = set.pages.iter().any(|s| s.info.continuation > self.info.continuation);
        let cut = onward.then(|| self.input.page.page_to_flow(self.input.page.trim()).bounds(frame.rect).height);
        Ok(Some(Outcome { scale: frame.scale, divides, whole, cut }))
    }

    fn place(&mut self, input: &mut Prepared, stories: &mut [Vec<Item>]) -> Result<Option<Set>> {
        let set = fit::place(input, self.geometry, stories, &mut vec![], self.job, self.trials);
        self.trials.originals = None;
        self.trials.outgoing.clear();
        // A page that cannot be laid out is no way out.
        self.job.cancel.check()?;
        Ok(set.ok())
    }

    fn changes(&mut self, k: usize, out: &mut Vec<FitChange>) -> Result<()> {
        let design = self.design().clone();
        let f = &design.frames()[k];
        let mm = self.mm();
        let path = |f: &Value, key: &str| -> Arc<str> {
            let own = f["fieldPaths"][key].as_str().map(Arc::from);
            own.unwrap_or_else(|| format!("{}/{key}", f["configPath"].as_str().unwrap_or_default()).into())
        };
        let length = |v: f64| json!({"value": v, "unit": "mm"});
        let excess = self.info.frames[self.i].overflow;

        let shrinks = f["fit"]["shrinkText"] != false;
        let from =
            if shrinks { f["fit"]["minScale"].as_f64().unwrap_or(0.9).min(self.info.frames[self.i].scale) } else { 1. };
        if from > LEAST + 1e-6 && self.story(k).is_some() {
            let patched = design.with_frame(k, |f| {
                f["fit"]["tried"] = from.into();
                f["fit"]["minScale"] = LEAST.into();
                f["fit"]["shrinkText"] = true.into();
            });
            if let Some(o) = self.attempt(patched)?.filter(|o| o.scale < from - 1e-6) {
                let word = (o.divides || o.whole).then_some(o.whole && !o.divides);
                let also = (!shrinks).then(|| path(f, "fit/shrinkText"));
                out.push(FitChange::Text { path: path(f, "fit/minScale"), scale: o.scale, also, word });
            }
        }

        let holds = self.holds(self.i);
        let fixed = f["height"].is_object() && f["height"].get("value").is_some();
        if holds && (fixed || f["maxHeight"].is_object()) {
            let want = ((self.height(self.i) + excess) / mm - 1e-6).ceil();
            let patched = design.with_frame(k, |f| {
                f["maxHeight"] = length(want);
                if fixed {
                    f["minHeight"] = std::mem::replace(&mut f["height"], "auto".into());
                }
            });
            // The last of linked frames that the story came to takes all of
            // the rest, so a higher one always holds it.
            let last = self.info.continuation > 0
                && self.story(k).is_some_and(|s| design.chain(&self.input.plan.stories[s].head).len() > 1)
                && !design.order().iter().any(|step| step.group.is_some() && step.frames.contains(&k));
            // No frame is higher than its page.
            let trim = self.input.page.trim();
            let page = self.input.page.page_to_flow(trim).bounds(trim).height;
            // Nor does it help to raise it past the room that it has, though
            // the rest of a story would find other pages.
            let reaches = |o: Outcome| o.cut.is_none_or(|height| height > (want - 1.) * mm);
            if want * mm <= page + 0.5 && (last || self.attempt(patched)?.is_some_and(reaches)) {
                out.push(FitChange::Highest { path: path(f, "maxHeight"), height: want });
            }
        }

        let group = design.order().iter().chain(design.instances().iter().flat_map(|m| &m.steps));
        let group = group.filter(|s| s.group.is_some_and(|g| design.groups()[g]["modules"] != true));
        let group = group.into_iter().find(|s| s.frames.contains(&k));
        for &other in group.map_or(&[][..], |s| &s.frames) {
            let g = &design.frames()[other];
            let least = self.px(&g["minHeight"]);
            if other == k || g["pin"] == true || !g["minHeight"].is_object() {
                continue;
            }
            // The least height of an empty frame is the room it stands for.
            let name = g["name"].as_str().unwrap_or_default();
            let Some(i) = self.info.frames.iter().position(|f| &*f.name == name).filter(|&i| self.holds(i)) else {
                continue;
            };
            let Some(s) = self.story(other).filter(|_| self.info.continuation == 0) else { continue };
            let format = &self.input.formats[other];
            let need = fit::height(&self.stories[s], format, format.scale);
            if (self.height(i) - least).abs() > 0.5 || need >= least - mm {
                continue;
            }
            let lowered = (need / mm - 1e-6).ceil().max(((least - excess) / mm + 1e-6).floor());
            if lowered * mm >= least - 0.5 {
                continue;
            }
            if self.attempt(design.with_frame(other, |f| f["minHeight"] = length(lowered)))?.is_some() {
                out.push(FitChange::Lowest { path: path(g, "minHeight"), height: lowered, frame: name.into() });
            }
        }
        if !holds && group.is_some() && f["minHeight"].is_object() {
            let lowered = (self.height(self.i) / mm + 1e-6).floor();
            if lowered * mm < self.px(&f["minHeight"]) - 0.5
                && self.attempt(design.with_frame(k, |f| f["minHeight"] = length(lowered)))?.is_some()
            {
                let frame = self.info.frames[self.i].name.clone();
                out.push(FitChange::Lowest { path: path(f, "minHeight"), height: lowered, frame });
            }
        }

        let ruled = |key: &str| f["overflow"][key].as_str().is_some_and(|s| !s.is_empty());
        let onward = ruled("continueIn") || ruled("unusedRule") || self.received(k);
        if holds && !onward {
            out.push(FitChange::Continue { path: path(f, "overflow/continueIn") });
        }
        if self.info.continuation == 0
            && let Some(id) = self.template()?
        {
            out.push(FitChange::Template { id });
        }
        Ok(())
    }

    /// Another template of the book with a frame of the same name, where
    /// everything on the page fits.
    fn template(&mut self) -> Result<Option<Arc<str>>> {
        let plan = self.trials.plan;
        let catalog = plan.styles.templates();
        let current = self.design().clone();
        let name = self.info.frames[self.i].name.clone();
        let ids = array(&plan.styles.settings["pageTemplates"]).iter().filter_map(|t| t["id"].as_str());
        let mut seen = std::collections::BTreeSet::from([current.id()]);
        for id in ids.filter(|id| seen.insert(id)) {
            let Some(base) = catalog.resolve(id, Side::Base) else { continue };
            let named = |f: &Value| {
                f["name"].as_str().is_some_and(|n| n == &*name || member(&name).is_some_and(|(base, _)| base == n))
            };
            if base.module() || base.spread() != current.spread() || !base.frames().iter().any(named) {
                continue;
            }
            if self.fits_with(id)? {
                return Ok(Some(id.into()));
            }
        }
        Ok(None)
    }

    fn fits_with(&mut self, id: &str) -> Result<bool> {
        let plan = self.trials.plan;
        let chapter = self.input.chapter;
        let mut source = self.input.source.clone();
        source.fence.attrs.insert("template".into(), id.into());
        let Some(assignment) = plan.styles.templates().plan(&plan.chapters[chapter], &source)? else {
            return Ok(false);
        };
        if !assignment.loose.is_empty() || !self.input.received.is_empty() {
            return Ok(false);
        }
        let place = (Some(&self.input.place.1), None);
        let Ok(mut input) = Prepared::new(plan, chapter, source, assignment, place) else { return Ok(false) };
        input.at = self.before.at;
        let mut stories: Vec<Vec<Item>> = input.plan.stories.iter().map(|_| vec![]).collect();
        let start = input.source.blocks.start;
        for item in self.before.stories.iter().flatten() {
            let owner = item.id.index.checked_sub(start).and_then(|i| *input.owners.get(i)?);
            let Some(s) = owner else { return Ok(false) };
            stories[s].push(item.clone());
        }
        for (s, story) in stories.iter_mut().enumerate() {
            let indices = &input.plan.stories[s].indices;
            story.sort_by_key(|item| indices.iter().position(|&i| i == item.id.index));
            let Some(k) = input.plan.template.frame_index(&input.plan.stories[s].head) else { return Ok(false) };
            let format = &input.formats[k];
            for item in story.iter_mut() {
                // What is no text was measured for the frame it was in.
                if !matches!(item.content, Content::Text { .. } | Content::Control(_)) {
                    let from = self.before.formats.iter().map(|f| f.measure);
                    if !from.into_iter().any(|w| (w - format.measure).abs() < 1e-8) {
                        return Ok(false);
                    }
                    continue;
                }
                if let Some(b) = plan.chapters[chapter].block(item.id.index)
                    && matches!(b.kind, crate::BlockKind::Paragraph)
                {
                    item.style = plan.styles.of_in(b, &format.body);
                }
            }
            self.trials.remeasure(story, fit::Cursor::default(), format.measure, Some(format), false, self.job)?;
        }
        let Some(set) = self.place(&mut input, &mut stories)? else { return Ok(false) };
        let sheets = if input.plan.template.spread() { 2 } else { 1 };
        let whole =
            |s: &super::Sheet| s.info.overflows.is_empty() && s.info.frames.iter().all(|f| f.continues_to.is_none());
        Ok(set.pages.len() == sheets && set.pages.iter().all(whole))
    }
}
