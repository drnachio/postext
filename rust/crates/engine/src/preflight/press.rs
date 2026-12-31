use super::{Check, Level, PreflightIssue, Scan};
use crate::{
    CancellationToken, Color, Result,
    color::{Separation, Spot, coverage, ink_key, ink_name_problem, printable_ink_name},
};
use std::collections::{HashMap, HashSet};
impl Scan<'_> {
    pub(super) fn press(&mut self) {
        let page = self.options.page_offset;
        let print = self.print;
        let issues = &mut self.report.issues;
        let warn = |check| PreflightIssue::new(check, Level::Warning, page);
        let info = |check| PreflightIssue::new(check, Level::Info, page);
        if let Some(black) = print.rich_black
            && coverage(black) > print.ink_limit + 0.5 + 1e-10
        {
            issues.push(warn(Check::InkLimit {
                color: "rich-black".into(),
                coverage: coverage(black).round(),
                limit: print.ink_limit,
            }))
        }
        let diagrams = &self.view.styles.settings["diagramStyle"];
        if diagrams["singleInk"] == true
            && diagrams["inkColor"].is_object()
            && let Some(Separation::Spot(s)) = print.authored(Color::read(&diagrams["inkColor"], Color::CLEAR))
        {
            self.used.insert(s.name.clone());
        }
        let mut external = vec![];
        {
            let mut found = HashSet::new();
            for (file, id) in &self.svg {
                let names = match self.options.svg_inks {
                    Some(probe) => probe(file),
                    None => {
                        let Ok(bytes) = self.view.document().file(file) else { continue };
                        crate::media::svg::spot_names(&bytes)
                    }
                };
                for name in names {
                    let entry = print.entry(&name);
                    if entry.is_some_and(|e| e.process) {
                        continue;
                    }
                    let plate = entry.map_or(&name, |e| &e.name);
                    if let Some((_, s)) = print.spots().find(|(_, s)| ink_key(&s.name) == ink_key(plate)) {
                        self.used.insert(s.name.clone());
                    } else if found.insert(plate.clone()) {
                        external.push((plate.clone(), file, id, entry.and_then(|e| e.alternate).is_some()))
                    }
                }
            }
        }
        let mut used = vec![];
        let mut conflicts = vec![];
        let mut first = HashMap::<&str, &Spot>::new();
        for (_, s) in print.spots().filter(|(_, s)| self.used.contains(&s.name)) {
            if let Some(a) = first.get(s.name.as_str()) {
                if (a.alternate != s.alternate || a.overprint != s.overprint || a.finish != s.finish)
                    && !conflicts.contains(&s.name)
                {
                    conflicts.push(s.name.clone())
                }
            } else {
                first.insert(&s.name, s);
                used.push(s.name.clone());
            }
        }
        used.extend(external.iter().map(|(name, ..)| name.clone()));
        if !used.is_empty() {
            issues.push(info(Check::SpotInks(used.clone())))
        }
        for name in conflicts {
            issues.push(warn(Check::SpotInkConflict(name)))
        }
        for (name, file, id, defined) in external {
            if !defined {
                issues.push(warn(Check::SpotInkUndefined(name)).media(file, id))
            }
        }
        let mut groups = Vec::<(String, Vec<String>)>::new();
        for ink in used {
            if let Some(problem) = ink_name_problem(&ink) {
                issues.push(warn(Check::SpotInkName { written: printable_ink_name(&ink), ink: ink.clone(), problem }))
            }
            let key = ink_key(&ink);
            if let Some((_, group)) = groups.iter_mut().find(|(k, _)| k == &key) {
                group.push(ink)
            } else {
                groups.push((key, vec![ink]))
            }
        }
        for (_, group) in groups {
            if group.len() > 1 {
                issues.push(warn(Check::SpotInkSimilar(group)))
            }
        }
        let mut first = vec![];
        let mut last = vec![];
        let mut seen = HashSet::new();
        for (_, s) in print.spots() {
            if let Some((finish, sheen)) = s.finish
                && self.used.contains(&s.name)
                && seen.insert(&s.name)
            {
                issues.push(info(Check::SpotInkFinish { ink: s.name.clone(), finish, sheen }));
                if finish == "white" {
                    first.push(s.name.clone())
                }
                if finish == "varnish" {
                    last.push(s.name.clone())
                }
            }
        }
        if !first.is_empty() || !last.is_empty() {
            issues.push(info(Check::InkPressOrder { first, last }))
        }
        for (name, c, index) in &self.white {
            issues.push(PreflightIssue::new(
                Check::WhiteInkOnWhite { ink: name.clone(), color: *c },
                Level::Warning,
                *index,
            ))
        }
        for &c in &print.overprint {
            if !self.colors.contains_key(&c) {
                continue;
            }
            let blank = match print.authored(c) {
                Some(Separation::Spot(_)) => false,
                Some(Separation::Process(c)) => coverage(*c) < 0.5,
                None => c == Color::WHITE,
            };
            if blank {
                issues.push(PreflightIssue::new(Check::OverprintWhite(c), Level::Critical, page))
            }
        }
    }
    pub(super) fn plates(&mut self, cancel: &CancellationToken) -> Result<()> {
        let policy = self.print;
        let plates = &policy.plates;
        if plates.inks.is_empty() {
            return Ok(());
        }
        let page = self.options.page_offset;
        let issues = &mut self.report.issues;
        let issue = |check, delta: Option<f64>| {
            PreflightIssue::new(check, if delta.is_none_or(|d| d > 6.) { Level::Warning } else { Level::Info }, page)
        };
        issues.push(PreflightIssue::new(
            Check::PlatesJob {
                plates: plates.inks.iter().map(|p| p.name.clone()).collect(),
                images: plates.images.iter().map(|&i| plates.inks[i].name.clone()).collect(),
            },
            Level::Info,
            page,
        ));
        for p in &plates.inks {
            if p.alternate.is_none() {
                issues.push(issue(Check::PlateUndefined(p.name.clone()), None))
            }
        }
        let delta = |c| self.options.transform.map(|t| policy.mix(c, t).map(|m| m.delta_e)).transpose();
        for &c in &self.ordered {
            cancel.check()?;
            if let Some(Separation::Process(v)) = policy.authored(c) {
                let channels = plates.missing(*v);
                if !channels.is_empty() {
                    let delta_e = delta(c)?;
                    issues.push(issue(Check::OffPlateCmyk { color: c, channels, delta_e }, delta_e))
                }
            } else if let Some(delta_e) = delta(c)?
                && delta_e > 6.
            {
                issues.push(issue(Check::OffPlateColor { color: c, delta_e }, Some(delta_e)))
            }
        }
        let mut missing = Vec::<(String, Option<f64>)>::new();
        for (c, s) in policy.spots() {
            cancel.check()?;
            if self.used.contains(&s.name) && plates.index(&s.name).is_none() {
                let d = delta(c)?;
                if let Some((_, old)) = missing.iter_mut().find(|(n, _)| *n == s.name) {
                    if d > *old {
                        *old = d
                    }
                } else {
                    missing.push((s.name.clone(), d))
                }
            }
        }
        for (ink, delta_e) in missing {
            issues.push(issue(Check::OffPlateInk { ink, delta_e }, delta_e))
        }
        Ok(())
    }
}
