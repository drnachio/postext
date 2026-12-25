//! What changed between two builds of a book, page by page. The pages set
//! exactly as before are matched in order. What lies between two matches is
//! paired: a page with the same lines elsewhere has moved, and one with
//! other lines has changed.
#[cfg(feature = "download")]
mod note;

/// A build without the network sends no notes.
#[cfg(not(feature = "download"))]
mod note {
    use crate::{Failure, Result};

    pub fn post(_: &str, _: &str, _: Option<&str>, _: bool) -> Result<serde_json::Value> {
        Err(Failure::new("this executable was built without the `download` feature, which it needs to send a note"))
    }
}

use crate::{
    Args, Failure, Report, Result, digest,
    input::{self, Book},
    output, settings, variants,
};
use postext::engine::publication::{Bitmap, Rasterizer};
use postext::engine::{CancellationToken, ExportOptions, Format, Snapshot};
use serde_json::{Value, json};
use std::path::Path;
use std::time::Instant;

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Changed,
    Moved,
    Added,
    Removed,
}

impl Kind {
    const ALL: [Self; 4] = [Self::Changed, Self::Moved, Self::Added, Self::Removed];

    fn name(self) -> &'static str {
        match self {
            Self::Changed => "changed",
            Self::Moved => "moved",
            Self::Added => "added",
            Self::Removed => "removed",
        }
    }
}

struct Change {
    kind: Kind,
    before: Option<usize>,
    after: Option<usize>,
}

struct Pages {
    before: Vec<Value>,
    after: Vec<Value>,
    changes: Vec<Change>,
    unchanged: usize,
}

/// The matches of the longest common subsequence.
fn common(a: &[Value], b: &[Value], same: impl Fn(&Value, &Value) -> bool) -> Vec<(usize, usize)> {
    let width = b.len() + 1;
    // Beyond this the pages are paired in order.
    if (a.len() + 1).saturating_mul(width) > 25_000_000 {
        return vec![];
    }
    let mut table = vec![0_u32; (a.len() + 1) * width];
    for i in (0..a.len()).rev() {
        for j in (0..b.len()).rev() {
            table[i * width + j] = if same(&a[i], &b[j]) {
                table[(i + 1) * width + j + 1] + 1
            } else {
                table[(i + 1) * width + j].max(table[i * width + j + 1])
            };
        }
    }
    let (mut i, mut j) = (0, 0);
    let mut out = Vec::new();
    while i < a.len() && j < b.len() {
        if same(&a[i], &b[j]) {
            out.push((i, j));
            i += 1;
            j += 1;
        } else if table[(i + 1) * width + j] >= table[i * width + j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }
    out
}

impl Pages {
    fn new(before: Vec<Value>, after: Vec<Value>) -> Self {
        let same = |a: &Value, b: &Value| a["places"] == b["places"] && a["chapter"] == b["chapter"];
        let head = before.iter().zip(&after).take_while(|(a, b)| same(a, b)).count();
        let rest = before[head..].iter().rev().zip(after[head..].iter().rev());
        let tail = rest.take_while(|(a, b)| same(a, b)).count();
        let (a, b) = (before.len() - tail, after.len() - tail);
        let mut matches: Vec<(usize, usize)> = (0..head).map(|i| (i, i)).collect();
        matches.extend(common(&before[head..a], &after[head..b], same).into_iter().map(|(i, j)| (i + head, j + head)));
        matches.extend((0..tail).map(|k| (a + k, b + k)));
        let unchanged = matches.len();
        let (mut i, mut j) = (0, 0);
        let mut changes = Vec::new();
        for (to_i, to_j) in matches.into_iter().chain([(before.len(), after.len())]) {
            while i < to_i || j < to_j {
                let (old, new) = ((i < to_i).then_some(i), (j < to_j).then_some(j));
                let kind = match (old, new) {
                    (Some(i), Some(j)) if before[i]["text"] == after[j]["text"] => Kind::Moved,
                    (Some(_), Some(_)) => Kind::Changed,
                    (None, _) => Kind::Added,
                    _ => Kind::Removed,
                };
                changes.push(Change { kind, before: old, after: new });
                i += usize::from(old.is_some());
                j += usize::from(new.is_some());
            }
            i = to_i + 1;
            j = to_j + 1;
        }
        Self { before, after, changes, unchanged }
    }

    fn count(&self, kind: Kind) -> usize {
        self.changes.iter().filter(|change| change.kind == kind).count()
    }

    fn page(&self, change: &Change) -> &Value {
        change.after.map_or_else(|| change.before.map_or(&Value::Null, |i| &self.before[i]), |j| &self.after[j])
    }

    /// The pages of each chapter before and after, and those that changed.
    fn chapters(&self) -> Vec<[usize; 4]> {
        let number = |page: &Value| page["chapter"].as_u64().unwrap_or(0) as usize;
        let last = self.before.iter().chain(&self.after).map(number).max().unwrap_or(0);
        let mut out: Vec<[usize; 4]> = (1..=last).map(|chapter| [chapter, 0, 0, 0]).collect();
        let changed = self.changes.iter().map(|change| self.page(change));
        for (column, page) in
            self.before.iter().map(|p| (1, p)).chain(self.after.iter().map(|p| (2, p))).chain(changed.map(|p| (3, p)))
        {
            if let Some(row) = number(page).checked_sub(1).and_then(|at| out.get_mut(at)) {
                row[column] += 1;
            }
        }
        out
    }

    fn to_json(&self) -> Value {
        let change = |change: &Change| {
            let mut out = json!({"kind": change.kind.name()});
            if let Some(i) = change.before {
                out["before"] = self.before[i].clone();
            }
            if let Some(j) = change.after {
                out["after"] = self.after[j].clone();
            }
            out
        };
        json!({
            "pagesBefore": self.before.len(),
            "pagesAfter": self.after.len(),
            "unchanged": self.unchanged,
            "changes": self.changes.iter().map(change).collect::<Vec<_>>(),
            "chapters": self.chapters().into_iter().map(|[chapter, before, after, changed]| {
                json!({"chapter":chapter, "before":before, "after":after, "changed":changed})
            }).collect::<Vec<_>>(),
        })
    }

    fn line(&self) -> String {
        if self.changes.is_empty() {
            return format!("no page changed ({} pages)", self.after.len());
        }
        let counts = Kind::ALL.map(|kind| format!("{} {}", self.count(kind), kind.name())).join(", ");
        format!("{} → {} pages: {counts}", self.before.len(), self.after.len())
    }

    /// The summary that a review shows.
    fn markdown(&self, title: &str, images: &[Option<String>]) -> String {
        let mut out = format!("### {title}\n\n");
        if self.changes.is_empty() {
            out += &format!("No page changed ({} pages).\n", self.after.len());
        } else {
            out += &format!("{}, {} unchanged.\n", self.line(), self.unchanged);
        }
        let touched: Vec<_> = self.chapters().into_iter().filter(|c| c[3] > 0 || c[1] != c[2]).collect();
        if !touched.is_empty() {
            out += "\n| Chapter | Pages before | Pages after | Changed |\n|---:|---:|---:|---:|\n";
            for [chapter, before, after, changed] in touched {
                out += &format!("| {chapter} | {before} | {after} | {changed} |\n");
            }
        }
        if !self.changes.is_empty() {
            out += "\n| Page | Change | Preview |\n|---|---|---|\n";
        }
        for (index, change) in self.changes.iter().enumerate() {
            let label = |page: Option<&Value>| page.and_then(|p| p["label"].as_str()).unwrap_or_default().to_owned();
            let before = label(change.before.map(|i| &self.before[i]));
            let after = label(change.after.map(|j| &self.after[j]));
            let place = match change.kind {
                Kind::Added => format!("new {after}"),
                Kind::Removed => format!("{before} (gone)"),
                _ if before == after => after,
                _ => format!("{before} → {after}"),
            };
            let image = images.get(index).and_then(Option::as_deref).unwrap_or_default();
            out += &format!("| {place} | {} | {image} |\n", change.kind.name());
        }
        out
    }
}

const GAP: usize = 24;

/// Before, after, and after with what changed in red over a faded page.
fn beside(before: Option<&Bitmap>, after: Option<&Bitmap>) -> Bitmap {
    let size = |f: fn(&Bitmap) -> u32| before.map_or(0, f).max(after.map_or(0, f)) as usize;
    let (width, height) = (size(|b| b.width), size(|b| b.height));
    let both = before.zip(after).filter(|(a, b)| (a.width, a.height) == (b.width, b.height));
    let columns = if both.is_some() { 3 } else { 2 };
    let whole = columns * width + (columns - 1) * GAP;
    let mut rgba = [217, 217, 217, 255].repeat(whole * height);
    let mut put = |column: usize, source: &Bitmap, pixel: &dyn Fn(usize) -> [u8; 3]| {
        let own = source.width as usize;
        for y in 0..source.height as usize {
            for x in 0..own {
                let at = (y * whole + column * (width + GAP) + x) * 4;
                rgba[at..at + 3].copy_from_slice(&pixel((y * own + x) * 4));
            }
        }
    };
    // Over white, like paper.
    let over = |bitmap: &Bitmap, at: usize| {
        let alpha = u32::from(bitmap.rgba[at + 3]);
        [0, 1, 2].map(|c| ((u32::from(bitmap.rgba[at + c]) * alpha + 255 * (255 - alpha)) / 255) as u8)
    };
    if let Some(before) = before {
        put(0, before, &|at| over(before, at));
    }
    if let Some(after) = after {
        put(1, after, &|at| over(after, at));
    }
    if let Some((before, after)) = both {
        put(2, after, &|at| {
            let (old, new) = (over(before, at), over(after, at));
            let distance: u32 = old.iter().zip(&new).map(|(a, b)| u32::from(a.abs_diff(*b))).sum();
            if distance < 24 { new.map(|c| 255 - (255 - c) / 4) } else { [220, 38, 38] }
        });
    }
    Bitmap { x: 0, y: 0, width: whole as u32, height: height as u32, rgba }
}

/// Lay out one side. The report keeps the findings of both, and describes
/// the last one.
fn compose(book: &Book, args: &Args, report: &mut Report) -> Result<Snapshot> {
    let mut own = Report::new(&args.command);
    let document = settings::apply(book, args, &mut own)?;
    let mut session = input::engine(args, &document)?.session(document)?;
    own.describe(book, args, &session)?;
    let view = session.compose_with(&CancellationToken::new(), |_| {})?;
    own.layout(&view, book, args)?;
    for key in ["book", "fonts", "pages"] {
        if !own.data[key].is_null() {
            report.data[key] = own.data[key].take();
        }
    }
    if let Value::Array(warnings) = own.data["warnings"].take() {
        warnings.into_iter().for_each(|warning| report.warn(warning));
    }
    Ok(view)
}

fn side(args: &Args, index: usize, report: &mut Report) -> Result<(Args, Book)> {
    let mut own = args.clone();
    own.inputs = vec![args.inputs[index].clone()];
    let start = Instant::now();
    let book = input::open(&own)?;
    report.time(["base", "head"][index], start);
    Ok((own, book))
}

/// Compare two compositions, and paint the pages that changed.
fn compare(
    [base, head]: [&Snapshot; 2],
    args: &Args,
    title: &str,
    sub: Option<&str>,
    report: &mut Report,
) -> Result<(Pages, String)> {
    let digests = |view: &Snapshot| -> Result<Vec<Value>> {
        Ok(match digest::layout(view)?["pageDigests"].take() {
            Value::Array(pages) => pages,
            _ => vec![],
        })
    };
    let (before, after) = (digests(base)?, digests(head)?);
    let pages = Pages::new(before, after);
    let mut images = Vec::new();
    if let Some(root) = args.get("images") {
        let start = Instant::now();
        let most = args.number("max-images", 0usize, usize::MAX, 40)?;
        let (format, ext) = match args.get("format").unwrap_or("png") {
            "png" => (Format::Png, "png"),
            "jpg" | "jpeg" => (Format::Jpeg, "jpg"),
            "webp" => (Format::WebP, "webp"),
            _ => return Err(Failure::usage("--format takes png, jpeg or webp")),
        };
        let quality = args.number("quality", 1, 100, 90)?;
        let mut options = ExportOptions {
            dpi: args.number("dpi", 1., 600., 72.)?,
            print_preview: args.flag("print-preview"),
            ..Default::default()
        };
        let mut painters = [Rasterizer::new(base), Rasterizer::new(head)];
        for change in pages.changes.iter().take(most) {
            let mut paint = |side: usize, page: Option<usize>| {
                options.page = page?;
                Some(painters[side].render(&options, &CancellationToken::new()))
            };
            let before = paint(0, change.before).transpose()?;
            let after = paint(1, change.after).transpose()?;
            let position = pages.page(change)["position"].as_u64().unwrap_or(0);
            let name = format!("page-{position:03}-{}.{ext}", change.kind.name());
            let name = sub.map_or_else(|| name.clone(), |sub| format!("{sub}/{name}"));
            let bytes = beside(before.as_ref(), after.as_ref()).encode(format, quality)?;
            output::file(args, report, &output::child(Path::new(root), &name)?, "image", &bytes, None)?;
            images.push(Some(match args.get("image-url") {
                Some(url) => format!("![{}]({}/{name})", change.kind.name(), url.trim_end_matches('/')),
                None => name,
            }));
        }
        report.time("images", start);
    }
    let markdown = pages.markdown(title, &images);
    if !args.flag("json") && !args.flag("quiet") {
        let prefix = sub.map_or_else(String::new, |name| format!("{name}: "));
        eprintln!("{prefix}{}", pages.line());
        let most = if args.flag("verbose") { usize::MAX } else { 12 };
        for change in pages.changes.iter().take(most) {
            let label = pages.page(change)["label"].as_str().unwrap_or_default();
            eprintln!("  {:<8} p. {label}", change.kind.name());
        }
    }
    Ok((pages, markdown))
}

/// The hosts that take a note.
const HOSTS: [&str; 3] = ["gitlab", "bitbucket", "azure"];

/// Put the summary on the request that the job runs for. The comparison
/// stands when the note cannot be sent.
fn comment(args: &Args, summary: &str, changed: bool, report: &mut Report) {
    let Some(host) = args.get("comment") else { return };
    match note::post(host, summary, args.get("artifacts-url"), changed) {
        Ok(sent) => {
            let action = sent["action"].as_str().unwrap_or_default();
            report.notes.push(match sent["reason"].as_str().filter(|_| action == "skipped") {
                Some(reason) => format!("no {host} note: {reason}"),
                None => format!("{action} the {host} note"),
            });
            report.data["comment"] = sent;
        }
        Err(e) => report.warn(json!({"kind":"diff.commentFailed", "severity":"warning", "data":{"host":host},
            "message":format!("The {host} note was not sent: {}", e.message)})),
    }
}

pub fn run(args: &Args, report: &mut Report) -> Result<()> {
    if let Some(host) = args.get("comment").filter(|host| !HOSTS.contains(host)) {
        return Err(Failure::usage(format!("--comment takes {} (got {host:?})", HOSTS.join(", "))));
    }
    let title = args.get("title").unwrap_or("Page changes");
    let mut found = Vec::new();
    let mut summary = String::new();
    let sides = [side(args, 0, report)?, side(args, 1, report)?];
    if variants::asked(args) {
        let mut data = Vec::new();
        for variant in variants::chosen(sides[1].1.doc.config(), args)? {
            if !sides[0].1.doc.config()["conditions"]["variants"][&variant].is_object() {
                report.warn(json!({"kind":"diff.variantNew", "severity":"info", "data":{"variant":variant},
                    "message":format!("[{variant}] the base declares no variant {variant:?}: not compared")}));
                continue;
            }
            let mut views = Vec::new();
            for (own, book) in &sides {
                let mut own = own.clone();
                own.set("variant", &variant);
                views.push(compose(book, &own, report)?);
            }
            let title = format!("{title}: {variant}");
            let (pages, markdown) = compare([&views[0], &views[1]], args, &title, Some(&variant), report)?;
            data.push(json!({"variant":variant, "diff":pages.to_json()}));
            if !summary.is_empty() {
                summary.push('\n');
            }
            summary += &markdown;
            found.push(pages);
        }
        report.data["variants"] = data.into();
    } else {
        let start = Instant::now();
        let [base, head] = &sides;
        let views = [compose(&base.1, &base.0, report)?, compose(&head.1, &head.0, report)?];
        report.time("layout", start);
        let (pages, markdown) = compare([&views[0], &views[1]], args, title, None, report)?;
        report.data["diff"] = pages.to_json();
        summary = markdown;
        found.push(pages);
    }
    if let Some(path) = args.get("summary") {
        output::file(args, report, Path::new(path), "markdown", summary.as_bytes(), None)?;
    }
    if !found.is_empty() && found.iter().all(|pages| pages.before.is_empty() && pages.after.is_empty()) {
        return Err(Failure::new("Neither book has pages"));
    }
    if !found.is_empty() {
        let changed = found.iter().any(|pages| !pages.changes.is_empty());
        comment(args, &summary, changed, report);
    }
    report.changed = args.flag("fail-on-change") && found.iter().any(|pages| !pages.changes.is_empty());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pages(list: &[(&str, &str)]) -> Vec<Value> {
        let page = |(index, (text, places)): (usize, &(&str, &str))| json!({"position":index + 1, "chapter":1, "label":(index + 1).to_string(), "text":text, "places":places});
        list.iter().enumerate().map(page).collect()
    }

    #[test]
    fn pages_are_matched_in_order() {
        let before = pages(&[("a", "1"), ("b", "2"), ("c", "3"), ("d", "4"), ("e", "5")]);
        let after = pages(&[("a", "1"), ("b", "9"), ("x", "7"), ("y", "8"), ("d", "4"), ("e", "5")]);
        let diff = Pages::new(before, after);
        let kinds: Vec<_> = diff.changes.iter().map(|change| change.kind.name()).collect();
        assert_eq!((kinds, diff.unchanged), (vec!["moved", "changed", "added"], 3));
        assert_eq!(diff.chapters(), [[1, 5, 6, 3]]);
        let text = diff.markdown("Page changes", &[Some("a.png".into())]);
        assert!(text.contains("5 → 6 pages: 1 changed, 1 moved, 1 added, 0 removed, 3 unchanged."));
        assert!(text.contains("| 2 | moved | a.png |") && text.contains("| new 4 | added |  |"), "{text}");
        let same = Pages::new(pages(&[("a", "1")]), pages(&[("a", "1")]));
        assert_eq!(same.markdown("T", &[]), "### T\n\nNo page changed (1 pages).\n");
    }

    #[test]
    fn what_changed_is_red() {
        let bitmap = |rgba: [u8; 8]| Bitmap { x: 0, y: 0, width: 2, height: 1, rgba: rgba.to_vec() };
        let (old, new) = (bitmap([0, 0, 0, 255, 9, 9, 9, 255]), bitmap([0, 0, 0, 255, 255, 255, 255, 255]));
        let image = beside(Some(&old), Some(&new));
        assert_eq!((image.width, image.height), (54, 1));
        assert_eq!(image.rgba[52 * 4..], [192, 192, 192, 255, 220, 38, 38, 255]);
        assert_eq!(beside(None, Some(&new)).width, 28);
    }
}
