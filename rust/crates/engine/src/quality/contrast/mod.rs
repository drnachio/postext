//! Evaluate foreground and ground colors on a retained page. Raster
//! content is reported as unknown unless covered by an opaque fill.
mod model;
mod scan;
pub use model::*;

use crate::{CancellationToken, Color, Result, Snapshot, color::srgb_to_linear, style::dim};
use serde_json::Value;
use std::collections::HashMap;

pub(crate) fn luminance(c: Color) -> f64 {
    let [r, g, b] = c.channels().map(srgb_to_linear);
    0.2126 * r + 0.7152 * g + 0.0722 * b
}
fn ratio(a: f64, b: f64) -> f64 {
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}
/// Relative luminance ratio of two opaque display colors. Alpha is ignored.
pub fn screen_contrast(a: Color, b: Color) -> f64 {
    ratio(luminance(a), luminance(b))
}

fn allow(v: &Value) -> Option<AcceptedContrast> {
    let read = |k: &str| -> Option<Option<Color>> {
        let Some(value) = v.get(k) else { return Some(None) };
        let hex = value.as_str()?.trim();
        if hex.starts_with('#') {
            Color::from_hex(hex).map(Some)
        } else {
            Color::from_hex(&format!("#{hex}")).map(Some)
        }
    };
    let fg = read("fg")?;
    let bg = read("bg")?;
    let style = v["style"].as_str().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
    (fg.is_some() || bg.is_some() || style.is_some()).then(|| AcceptedContrast {
        fg,
        bg,
        style,
        reason: v["reason"].as_str().unwrap_or("").into(),
    })
}
struct Policy {
    level: ContrastLevel,
    media: ContrastMedia,
    enabled: bool,
    reversed: bool,
    minimum: f64,
    fine: f64,
    light: f64,
    allow: Vec<AcceptedContrast>,
}
impl Policy {
    fn new(view: &Snapshot, options: &ContrastOptions<'_>) -> Self {
        let cfg = &view.styles().settings;
        let c = &cfg["contrast"];
        let rev = &c["reversedText"];
        let dpi = view.styles().page.dpi;
        let pt = |key: &str, fallback: f64| {
            dim(&rev[key], dpi, view.styles().body.text.size, dpi * fallback / 72.) / dpi * 72.
        };
        Self {
            enabled: c["enabled"] != false,
            level: if c["level"] == "AAA" { ContrastLevel::AAA } else { ContrastLevel::AA },
            media: options.media.unwrap_or_else(|| view.contrast_media(options.preflight)),
            reversed: rev["enabled"] != false,
            minimum: pt("minSize", 8.),
            fine: pt("minFineSize", 12.),
            light: rev["lightWeight"].as_f64().unwrap_or(300.),
            allow: c["allow"].as_array().into_iter().flatten().filter_map(allow).collect(),
        }
    }
    fn reversal(&self, point: f64, weight: u16, italic: bool, inks: usize) -> Option<Reversal> {
        let small = point < self.minimum - 1e-6;
        let fine = point < self.fine - 1e-6;
        let italic = fine && italic;
        let light = fine && f64::from(weight) <= self.light;
        if inks == 0 || !(small || italic || light) {
            return None;
        }
        let minimum = if italic || light { self.fine } else { self.minimum };
        Some(Reversal { small, italic, light, minimum_pt: (minimum * 10.).round() / 10., inks })
    }
}
impl Snapshot {
    /// Effective media for the edition. Preflight adds print to automatic
    /// selection while honoring an explicit selection by the author.
    pub fn contrast_media(&self, preflight: bool) -> ContrastMedia {
        let cfg = &self.styles().settings;
        match cfg["contrast"]["mode"].as_str() {
            Some("screen") => ContrastMedia::Screen,
            Some("print") => ContrastMedia::Print,
            Some("both") => ContrastMedia::Both,
            _ if preflight
                || self.styles().print().standard != "none"
                || (cfg["pdfGeneration"]["forceColorSpace"] == true
                    && cfg["pdfGeneration"]["colorSpace"] == "cmyk")
                || cfg["page"]["cutLines"]["enabled"] == true =>
            {
                ContrastMedia::Both
            }
            _ => ContrastMedia::Screen,
        }
    }
    /// Review the book's contrast policy with its configured output profile.
    pub fn contrast(&self) -> Result<ContrastReport> {
        self.contrast_with(&ContrastOptions::default(), &CancellationToken::new())
    }
    /// Review all placed text, keeping full-precision ratios for inspection.
    /// A disabled check skips profile loading and returns an empty inventory.
    pub fn contrast_with(&self, options: &ContrastOptions<'_>, cancel: &CancellationToken) -> Result<ContrastReport> {
        cancel.check()?;
        let policy = Policy::new(self, options);
        let mut report = ContrastReport {
            enabled: policy.enabled,
            level: policy.level,
            media: policy.media,
            pairs: vec![],
            issues: vec![],
            unknown_backgrounds: 0,
        };
        if policy.enabled {
            let transform = if policy.media.print() && options.transform.is_none() {
                Some(self.styles().print().transform(self.document())?)
            } else {
                None
            };
            scan::collect(self, &policy, options.transform.or(transform.as_ref()), &mut report, cancel)?;
            report.issues = issues(&policy, &report.pairs);
        }
        Ok(report)
    }
}

fn issues(policy: &Policy, pairs: &[ContrastPair]) -> Vec<ContrastIssue> {
    let mut result: Vec<ContrastIssue> = vec![];
    let mut groups = HashMap::new();
    for p in pairs {
        let bad_screen = policy.media.screen() && p.screen < p.required;
        let bad_print = policy.media.print() && p.print.is_some_and(|r| r < p.required);
        let mut add = |threshold: u64, problem: ContrastProblem| {
            let key = (p.color, p.background, threshold, p.accepted.is_some());
            if let Some(&i) = groups.get(&key) {
                let item: &mut ContrastIssue = &mut result[i];
                let pair = &mut item.pair;
                pair.count += p.count;
                if p.size_pt < pair.size_pt {
                    pair.size_pt = p.size_pt;
                    pair.weight = p.weight;
                    pair.italic = p.italic;
                }
                if let (ContrastProblem::ReversedText(a), ContrastProblem::ReversedText(b)) =
                    (&mut item.problem, problem)
                {
                    a.minimum_pt = a.minimum_pt.max(b.minimum_pt);
                    a.italic |= b.italic;
                    a.light |= b.light;
                    a.small |= b.small;
                    pair.reversed = Some(*a);
                }
            } else {
                groups.insert(key, result.len());
                result.push(ContrastIssue { problem, pair: p.clone() });
            }
        };
        if bad_screen || bad_print {
            let failing = match (bad_screen, bad_print) {
                (true, true) => ContrastMedia::Both,
                (true, false) => ContrastMedia::Screen,
                _ => ContrastMedia::Print,
            };
            add(p.required.to_bits(), ContrastProblem::LowContrast { failing });
        }
        if policy.media.print()
            && policy.reversed
            && let Some(reversed) = p.reversed
        {
            add(0, ContrastProblem::ReversedText(reversed));
        }
    }
    let order = |issue: &ContrastIssue| {
        let p = &issue.pair;
        let (kind, rank) = match issue.problem {
            ContrastProblem::LowContrast { .. } => {
                let screen = if policy.media.screen() { p.screen } else { f64::INFINITY };
                let print = if policy.media.print() { p.print.unwrap_or(f64::INFINITY) } else { f64::INFINITY };
                (0, (screen.min(print) * 100.).floor())
            }
            ContrastProblem::ReversedText(_) => (1, p.size_pt),
        };
        (p.accepted.is_some(), kind, rank.to_bits(), p.page)
    };
    result.sort_by_key(order);
    result
}
