//! The weight of an EPUB, with the words of the existing command.
use super::Report;
use postext::engine::publication::EpubWeight;

fn size(bytes: usize) -> String {
    let n = bytes as f64;
    match bytes {
        0..1024 => format!("{bytes} B"),
        1024..1_048_576 => format!("{:.1} KB", n / 1024.),
        _ => format!("{:.1} MB", n / 1_048_576.),
    }
}

fn lines(w: &EpubWeight) -> Vec<String> {
    let mut out = vec![format!(
        "EPUB weight {} in {} files (pictures {}, fonts {}, text {})",
        size(w.bytes),
        w.files.len(),
        size(w.of("image")),
        size(w.of("font")),
        size(w.of("text") + w.of("style"))
    )];
    if !w.pictures.is_empty() {
        let saved = w.saved();
        let sign = if saved < 0 { "-" } else { "" };
        let mut line = format!(
            "  {} pictures made lighter, {sign}{} saved",
            w.pictures.len(),
            size(saved.unsigned_abs() as usize)
        );
        if w.converted() > 0 {
            line += &format!(", {} written in another format", w.converted());
        }
        out.push(line);
    }
    let d = &w.delivery;
    let money = |n: f64| format!("{} {n:.2}", d.currency);
    out.push(format!(
        "  delivery on amazon.{}: {:.2} MB × {}/MB = {} per sale",
        d.marketplace,
        d.megabytes,
        money(d.rate),
        money(d.fee)
    ));
    for r in &d.royalties {
        let lost = money(r.without_fee - r.royalty);
        out.push(format!("    at {}: royalty {} ({lost} lost to delivery)", money(r.price), money(r.royalty)));
    }
    out.push("  heaviest files:".into());
    out.extend(w.heaviest().iter().map(|f| format!("    {:>9}  {}", size(f.bytes), f.path)));
    out
}

impl Report {
    /// Adds the weight to the last output, which is the EPUB.
    pub fn weight(&mut self, weight: &EpubWeight) {
        if let Some(output) = self.data["outputs"].as_array_mut().and_then(|list| list.last_mut()) {
            output["report"] = weight.to_json();
        }
        if weight.shown {
            self.notes.extend(lines(weight));
        }
    }
}
