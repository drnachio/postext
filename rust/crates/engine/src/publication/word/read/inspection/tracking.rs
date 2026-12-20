//! Recover authored tracking without overriding a book's design.
use super::{CancellationToken, Error, Result, Role, Targets, Value, WordDocument};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};

/// Destination of a Word paragraph style's tracking.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum StyleTarget {
    /// Named paragraph style.
    Paragraph(String),
    /// An unnamed heading level or a specific named heading style.
    Heading(u8, Option<String>),
    /// Title of a named callout.
    CalloutTitle(String),
}
impl StyleTarget {
    fn from_role(role: Role) -> Option<Self> {
        match role {
            Role::Paragraphs(id) => Some(Self::Paragraph(id)),
            Role::Heading(n, id) => Some(Self::Heading(n, (!id.is_empty()).then_some(id))),
            Role::Callout(id, true) => Some(Self::CalloutTitle(id)),
            _ => None,
        }
    }

    fn destination<'a>(&self, config: &'a mut Value) -> Option<&'a mut Value> {
        let (key, name) = match self {
            Self::Paragraph(id) => ("paragraphStyles", id),
            Self::Heading(_, Some(id)) => ("headingStyles", id),
            Self::CalloutTitle(id) => ("calloutStyles", id),
            Self::Heading(level, None) => {
                let headings = config.as_object_mut()?.entry("headings").or_insert_with(|| json!({}));
                let levels = headings.as_object_mut()?.entry("levels").or_insert_with(|| json!([])).as_array_mut()?;
                if let Some(i) = levels.iter().position(|v| v["level"].as_u64() == Some(u64::from(*level))) {
                    return levels.get_mut(i);
                }
                levels.push(json!({"level":level}));
                return levels.last_mut();
            }
        };
        let found = config.get_mut(key)?.as_array_mut()?.iter_mut().find(|s| s["id"].as_str() == Some(name))?;
        if matches!(self, Self::CalloutTitle(_)) {
            return Some(found.as_object_mut()?.entry("titleStyle").or_insert_with(|| json!({})));
        }
        Some(found)
    }

    fn value(&self) -> Value {
        match self {
            Self::Paragraph(name) => json!({"kind":"paragraphs","style":name}),
            Self::Heading(level, None) => json!({"kind":"heading","level":level}),
            Self::Heading(level, Some(name)) => json!({"kind":"heading","level":level,"style":name}),
            Self::CalloutTitle(name) => json!({"kind":"calloutTitle","type":name}),
        }
    }
}

/// A non-zero character spacing inherited by at least one paragraph.
#[derive(Clone, Debug, PartialEq)]
pub struct StyleTracking {
    /// Original Word style name.
    pub style: String,
    /// Proposed Postext destination.
    pub target: StyleTarget,
    /// Tracking in ems, rounded to four decimal places.
    pub em: f64,
}
impl StyleTracking {
    fn setting(&self) -> Value {
        json!({"unit":"em","value":self.em})
    }
    fn value(&self) -> Value {
        json!({"style":self.style,"target":self.target.value(),"letterSpacing":self.setting()})
    }
}

/// Config after filling missing tracking on styles which can represent it.
#[derive(Clone, Debug, PartialEq)]
pub struct Tracking {
    /// Original settings plus just the accepted tracking.
    pub config: Value,
    /// Changes in order of decreasing source style frequency.
    pub applied: Vec<StyleTracking>,
    /// Overrides left untouched, and destinations the project does not define.
    pub skipped: Vec<StyleTracking>,
}
impl Tracking {
    /// Project this result to the public `applyStyleTracking` contract.
    pub fn to_value(&self) -> Value {
        json!({"config":self.config,"applied":self.applied.iter().map(StyleTracking::value).collect::<Vec<_>>(),
            "skipped":self.skipped.iter().map(StyleTracking::value).collect::<Vec<_>>()})
    }
}

#[derive(Default)]
pub(super) struct Uses<'a>(BTreeMap<&'a str, (usize, usize)>);
impl<'a> Uses<'a> {
    pub fn record(&mut self, id: &'a str) {
        let order = self.0.len();
        self.0.entry(id).or_insert((0, order)).0 += 1;
    }

    pub fn resolve(
        self,
        doc: &WordDocument,
        targets: &Targets<'_>,
        config: &Value,
        cancel: &CancellationToken,
    ) -> Result<Tracking> {
        let config = match config {
            Value::Null => json!({}),
            Value::Object(_) => config.clone(),
            _ => return Err(Error::Configuration("expected editorial settings".into())),
        };
        let mut result = Tracking { config, applied: vec![], skipped: vec![] };
        let mut styles = self.0.into_iter().collect::<Vec<_>>();
        styles.sort_unstable_by_key(|(_, (count, order))| (std::cmp::Reverse(*count), *order));
        let mut seen = BTreeSet::new();
        for (id, _) in styles {
            cancel.check()?;
            let Some(style) = doc.styles.get(id).filter(|s| s.paragraph) else { continue };
            let Some(twips) = doc.chain(id).take(12).find_map(|s| s.spacing).filter(|&n| n != 0) else { continue };
            let Some(target) = StyleTarget::from_role(targets.style_role(id)) else { continue };
            if !seen.insert(target.clone()) {
                continue;
            }
            let half = doc.chain(id).take(12).find_map(|s| s.size).or(doc.default_size).unwrap_or(20);
            if half <= 0 {
                continue;
            }
            // Round ties toward +infinity, including negative tracking.
            let em = ((f64::from(twips) / 20. / (f64::from(half) / 2.)) * 10000. + 0.5).floor() / 10000.;
            if em == 0. {
                continue;
            }
            let item = StyleTracking { style: style.name.clone(), target, em };
            if let Some(dest) = item
                .target
                .destination(&mut result.config)
                .filter(|s| s.is_object() && s.get("letterSpacing").is_none())
            {
                dest["letterSpacing"] = item.setting();
                result.applied.push(item);
            } else {
                result.skipped.push(item);
            }
        }
        Ok(result)
    }
}
