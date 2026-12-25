//! The inventory of a book in the words of the 1.x command.
use super::{Args, Report, Result, Snapshot};
use crate::terminal::{bold, count, dim, yellow};
use serde_json::Value;

/// Where a book that is part of a longer one starts, in a line.
fn start(value: &Value) -> Option<String> {
    let start = value.as_object()?;
    let mut parts = vec![];
    if let Some(before) = value["pageIndexOffset"].as_u64() {
        let side = if before % 2 == 1 { "verso" } else { "recto" };
        parts.push(format!("after {} (page 1 is a {side})", count(before as usize, "page")));
    }
    let numbering = &value["pageNumbering"];
    match (numbering["startAt"].as_i64(), numbering["format"].as_str()) {
        (Some(at), Some(format)) => parts.push(format!("numbered from {at} ({format})")),
        (Some(at), None) => parts.push(format!("numbered from {at}")),
        (None, Some(format)) => parts.push(format!("numbered in {format}")),
        _ => (),
    }
    if let Some(chapter) = value["headings"]["h1"].as_u64().filter(|n| *n > 0) {
        parts.push(format!("after chapter {chapter}"));
    }
    if let Some(part) = start.get("part") {
        let text = |v: &Value| v.as_str().map(str::to_owned).or_else(|| v.as_i64().map(|n| n.to_string()));
        let named: Vec<_> = [&part["number"], &part["title"]].into_iter().filter_map(text).collect();
        parts.push(format!("in part {}", named.join(" ")));
    }
    let counters =
        ["resourceCounters", "resourceNumbers", "statementCounters", "footnoteNumber", "lineNumber", "afterPartPage"];
    let counters: Vec<_> = counters.into_iter().filter(|key| start.contains_key(*key)).collect();
    if !counters.is_empty() {
        parts.push(format!("with {}", counters.join(", ")));
    }
    Some(format!("starts {}", parts.join(", ")))
}

impl Report {
    /// The size of a composed book, in a line.
    pub(super) fn composed(&self, view: &Snapshot) {
        let doc = view.document();
        let chapters = count(doc.chapter_count(), "chapter");
        let time = self.data["timings"]["layout"].as_f64().unwrap_or(0.);
        let all = doc.chapter_count();
        let part = self.laid_out.filter(|n| *n < all).map(|n| format!(", {n} of {all} chapters laid out"));
        let part = part.unwrap_or_default();
        self.info(&format!("{}: {} pages in {chapters} ({time:.0} ms{part})", doc.name(), view.page_count()));
    }

    /// Says that a run took the threads it was given.
    pub fn threads(&self, view: &Snapshot, args: &Args) -> Result<()> {
        let workers =
            args.get("threads").filter(|n| *n != "auto").map_or(Ok(1), |_| args.number("threads", 1usize, 256, 1))?;
        if workers > 1 && view.document().chapter_count() > 1 {
            self.detail(&format!("  laid out on {workers} threads"));
        }
        Ok(())
    }

    /// What `info` prints for a reader.
    pub fn inventory(&self) -> String {
        let text = |v: &Value| v.as_str().unwrap_or_default().to_owned();
        let list = |key: &str| self.data[key].as_array().map(Vec::as_slice).unwrap_or_default();
        let book = &self.data["book"];
        let about = book["description"].as_str().filter(|s| !s.is_empty()).map(|s| format!(" — {s}"));
        let mut out = vec![format!("{}{}", bold(&text(&book["name"])), about.unwrap_or_default())];
        let own = &book["locale"];
        let others = book["locales"].as_array().map(|all| {
            let others: Vec<_> = all.iter().filter(|l| *l != own).filter_map(Value::as_str).collect();
            format!(" (also {})", others.join(", "))
        });
        let (kind, id) = (text(&book["kind"]), text(&book["id"]));
        out.push(format!("  {kind}, id {id}, locale {}{}", text(own), others.unwrap_or_default()));
        out.extend(start(&book["start"]).map(|line| format!("  {line}")));
        out.extend(self.data["pages"].as_u64().map(|n| format!("  {n} pages")));
        let chapters = list("chapters");
        out.extend([String::new(), bold(&format!("Chapters ({})", chapters.len()))]);
        for c in chapters {
            let pages = c["pages"].as_u64().map(|n| format!(", {n} pages")).unwrap_or_default();
            let file = c["file"].as_str().filter(|s| !s.is_empty()).map(|s| format!("  {s}")).unwrap_or_default();
            let more = dim(&format!("  {} words{pages}{file}", c["words"]));
            out.push(format!("  {:>3}  {}{more}", c["index"].as_u64().unwrap_or(0), text(&c["title"])));
        }
        let resources = self.data["resources"].as_object();
        let kinds = resources.into_iter().flatten().filter(|(kind, _)| *kind != "total");
        let kinds = kinds.map(|(kind, n)| format!("{n} {kind}")).collect::<Vec<_>>().join(", ");
        let kinds = if kinds.is_empty() { kinds } else { format!("  {kinds}") };
        out.push(String::new());
        out.push(bold(&format!("Resources ({})", self.data["resources"]["total"].as_u64().unwrap_or(0))) + &kinds);
        out.extend([String::new(), bold("Fonts")]);
        for font in list("fonts") {
            let source = text(&font["source"]);
            let tag = if source.contains("fallback") { yellow(&source) } else { dim(&source) };
            let cuts: Vec<_> = font["variants"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
            out.push(format!("  {:<28} {tag}  {}", text(&font["family"]), dim(&cuts.join(" "))));
        }
        out.join("\n")
    }
}
