use super::{Look, Looks, Role, names};
use indexmap::IndexMap;
use std::collections::HashSet;

fn title_like(l: &Look, body: Option<&Look>) -> bool {
    let Some(body) = body else { return false };
    if l.paragraphs == 0 {
        return false;
    }
    let mean = l.characters as f64 / l.paragraphs as f64;
    (3.0..=140.).contains(&mean)
        && l.sentences * 2 <= l.paragraphs
        && (l.pf.tabs.is_empty() || l.tabbed * 2 <= l.paragraphs)
        && (l.cf.point_size >= body.cf.point_size * 1.15
            || (l.cf.point_size >= body.cf.point_size && l.weight >= 600 && body.weight < 600))
}
impl Looks<'_> {
    pub(super) fn classify(&mut self, main: &HashSet<usize>) {
        let roles: Vec<_> = self.all.iter().map(|l| names::role(l.name)).collect();
        let plain = || self.all.iter().enumerate().filter(|(_, l)| l.paragraphs > 0 && l.pf.list.is_none());
        let local = plain().any(|(i, _)| main.contains(&i));
        self.body = plain()
            .filter(|(i, _)| !local || main.contains(i))
            .rev()
            .max_by_key(|(i, l)| {
                (l.sentences * 2 >= l.paragraphs && !matches!(roles[*i], Some(Role::Heading(_))), l.characters)
            })
            .map(|p| p.0);
        let mut headings = Vec::new();
        let mut free = Vec::new();
        let mut next = 0;
        let mut align = IndexMap::new();
        for (i, named) in roles.into_iter().enumerate() {
            let l = &self.all[i];
            if l.paragraphs == 0 {
                continue;
            }
            let body = self.body.map(|j| &self.all[j]);
            let (role, reason) = if l.pf.list.is_some() {
                (Role::List, "list settings")
            } else if self.body == Some(i) {
                (Role::Body, "most of the running text")
            } else if let Some(role) = named {
                (role, "style name")
            } else if title_like(l, body) {
                (
                    Role::Heading(0),
                    if body.is_some_and(|b| l.cf.point_size > b.cf.point_size) {
                        "larger than the body text"
                    } else {
                        "heavier than the body text, short lines"
                    },
                )
            } else if l.first.paragraph_style.is_some()
                && body.is_some_and(|b| b.first.paragraph_style == l.first.paragraph_style)
            {
                (Role::Style, "local overrides on the body style")
            } else {
                (Role::Style, "own look")
            };
            if let Role::Heading(level) = role {
                headings.push(i);
                *align.entry(l.pf.align).or_insert(0usize) += l.characters;
                if level == 0 { free.push(i) } else { next = next.max(level) }
            }
            self.all[i].role = role;
            self.all[i].reason = reason;
        }
        free.sort_by(|&a, &b| {
            let (a, b) = (&self.all[a], &self.all[b]);
            b.cf.point_size.total_cmp(&a.cf.point_size).then(b.weight.cmp(&a.weight))
        });
        let mut prev = None;
        for i in free {
            let l = &mut self.all[i];
            let style = (l.cf.point_size, l.weight);
            if prev != Some(style) {
                next = (next + 1).min(6);
            }
            l.role = Role::Heading(next);
            prev = Some(style);
        }
        let usual = align.into_iter().rev().max_by_key(|(_, n)| *n).map(|p| p.0);
        for i in headings {
            let l = &mut self.all[i];
            if !matches!(names::role(l.name), Some(Role::Heading(1..=6))) && Some(l.pf.align) != usual {
                l.role = Role::Style;
                l.reason = "set apart from the headings by its alignment";
            }
        }
    }
}
