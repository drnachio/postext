use super::{
    ArchiveSources,
    file::{File, Ref, name, refs, string},
    metadata::stamp,
    settings::Target,
};
use crate::{
    CancellationToken, Diagnostic, Result,
    publication::book::Book,
    vdt::{Object, Table},
};
use std::{collections::BTreeMap, fmt::Write};

fn safe(raw: &str) -> String {
    let mut out = String::new();
    for c in raw.chars() {
        if c.is_alphanumeric() || matches!(c, '.' | '-' | '_') {
            out.push(c)
        } else if !out.ends_with('-') {
            out.push('-')
        }
    }
    out.trim_matches('-').to_string()
}
fn field(out: &mut String, text: &str) {
    if text.contains(['"', ',', '\r', '\n']) {
        out.push('"');
        out.push_str(&text.replace('"', "\"\""));
        out.push('"');
    } else {
        out.push_str(text)
    }
}

fn csv(table: &Table) -> String {
    let mut out = String::new();
    let mut cells = table.cells.iter().peekable();
    for row in 0..table.rows {
        for col in 0..table.columns {
            if col > 0 {
                out.push(',')
            }
            if let Some(c) = cells.next_if(|cell| cell.row == row && cell.column == col) {
                field(&mut out, &c.content);
            }
        }
        out.push_str("\r\n");
    }
    out
}

/// Preserve the authored grid, including covered cells and unused rows.
fn source_csv(item: &serde_json::Value) -> Option<(&str, String)> {
    if item["kind"] != "table" {
        return None;
    }
    let id = item["id"].as_str()?;
    let rows = item["table"]["model"]["rows"].as_array().filter(|r| !r.is_empty())?;
    let mut out = String::new();
    for row in rows {
        for (i, cell) in row.as_array()?.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            if cell["hiddenBy"].is_null() {
                field(&mut out, cell["content"].as_str().unwrap_or_default());
            }
        }
        out.push_str("\r\n");
    }
    Some((id, out))
}
struct Files<'a> {
    file: &'a mut File,
    list: BTreeMap<String, Ref>,
    date: String,
    cancel: &'a CancellationToken,
}
impl Files<'_> {
    fn markdown(&mut self, i: usize, suggested: &str, text: &str) -> Result<()> {
        let mut filename = safe(suggested);
        if matches!(filename.as_str(), "" | "." | "..") {
            filename = format!("chapter-{}.md", i + 1);
        }
        self.attach(filename, "Markdown source", "text/markdown", text.as_bytes())
    }
    fn table(&mut self, key: &str, text: &str) -> Result<()> {
        let mut id = safe(key);
        if id.is_empty() {
            id = "table".into()
        }
        self.attach(format!("{id}.csv"), &format!("Data of table {key}"), "text/csv", text.as_bytes())
    }
    fn attach(&mut self, raw: String, desc: &str, ty: &str, bytes: &[u8]) -> Result<()> {
        self.cancel.check()?;
        let mut path = raw.clone();
        let mut next = 2;
        while self.list.contains_key(&path) {
            path = if let Some((base, ext)) = raw.rsplit_once('.') {
                format!("{base}-{next}.{ext}")
            } else {
                format!("{raw}-{next}")
            };
            next += 1;
        }
        let rel = if ty == "text/csv" { "Data" } else { "Source" };
        let stream = self.file.stream(
            &format!(
                "/Type /EmbeddedFile /Subtype {} /Params << /ModDate ({}) /Size {} >>",
                name(ty),
                self.date,
                bytes.len()
            ),
            bytes,
            true,
        )?;
        let filename = string(&path);
        let id=self.file.add(&format!("<< /Type /Filespec /F {filename} /UF {filename} /Desc {} /AFRelationship /{rel} /EF << /F {stream} /UF {stream} >> >>",string(desc)))?;
        self.list.insert(path, id);
        Ok(())
    }
}
/// The MathML of a formula as a file that goes with it.
pub(super) fn formula(file: &mut File, name: &str, xml: &str) -> Result<Ref> {
    let fields = format!(
        "/Type /EmbeddedFile /Subtype {} /Params << /Size {} >>",
        self::name("application/mathml+xml"),
        xml.len()
    );
    let stream = file.stream(&fields, xml.as_bytes(), true)?;
    let name = string(name);
    file.add(&format!(
        "<< /Type /Filespec /F {name} /UF {name} /Desc (MathML of the formula) /AFRelationship /Supplement /EF << /F {stream} /UF {stream} >> >>"
    ))
}
pub(super) fn collect(
    file: &mut File,
    book: &Book<'_>,
    target: Target,
    mut formulas: BTreeMap<String, Ref>,
    log: &mut Vec<Diagnostic>,
    cancel: &CancellationToken,
    sources: Option<&ArchiveSources>,
) -> Result<String> {
    // PDF/A-4f has to list every file that it carries, and to have a list
    // even when it carries none.
    let listed = target.level == Some('F');
    if !listed {
        formulas.clear();
    }
    if !target.source && !target.config && !target.tables && !listed {
        return Ok(String::new());
    }
    let mut f = Files { file, list: BTreeMap::new(), date: stamp(&book.meta.modified), cancel };
    let doc = book.view.document();
    let mut missing = vec![];
    if target.source {
        if let Some(given) = sources {
            if given.markdown.is_empty() {
                missing.push("source");
            }
            for (i, chapter) in given.markdown.iter().enumerate() {
                f.markdown(i, &chapter.name, &chapter.text)?;
            }
        } else {
            for (i, c) in doc.chapters().enumerate() {
                f.markdown(i, &c.file, &c.source.text())?;
            }
        }
    }
    if target.config {
        let config = match sources {
            Some(given) => given.config.as_ref(),
            None => {
                let authored = &doc.manifest()["config"];
                Some(if authored.is_object() { authored } else { doc.config() })
            }
        };
        if let Some(config) = config {
            let mut bytes = serde_json::to_vec_pretty(config).map_err(|e| crate::Error::Export(e.to_string()))?;
            bytes.push(b'\n');
            f.attach("postext.config.json".into(), "Postext configuration", "application/json", &bytes)?;
        } else {
            missing.push("config");
        }
    }
    if target.tables {
        let n = f.list.len();
        if let Some(given) = sources {
            for item in &given.resources {
                cancel.check()?;
                if let Some((id, data)) = source_csv(item) {
                    f.table(id, &data)?;
                }
            }
        } else {
            for item in &book.items {
                let read = item.read;
                if let Some(Object::Table(table)) = read.first.object.as_deref()
                    && table.rows > 0
                {
                    f.table(read.first.anchor.as_deref().unwrap_or(&item.key), &csv(table.entire()))?;
                }
            }
        }
        if n == f.list.len() {
            missing.push("data");
        }
    }
    if !missing.is_empty() {
        let value = missing.join(", ");
        let message = if sources.is_some() {
            format!("no archive sources supplied for {value}")
        } else {
            "no table data to attach".to_string()
        };
        log.push(Diagnostic::warning("pdfaAttachmentMissing", message).with("value", value));
    }
    let whole = if f.list.is_empty() {
        String::new()
    } else {
        format!(" /AF {}", refs(&f.list.values().copied().collect::<Vec<_>>()))
    };
    f.list.append(&mut formulas);
    if f.list.is_empty() && !listed {
        return Ok(String::new());
    }
    let mut names = String::from("<< /Names [");
    for (name, id) in &f.list {
        write!(names, " {} {id}", string(name))?
    }
    names.push_str(" ] >>");
    let names = f.file.add(&names)?;
    Ok(format!(" /Names << /EmbeddedFiles {names} >>{whole}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Chapter, Document, Engine, ExportOptions, Format};
    use serde_json::json;

    #[test]
    fn original_sources_are_local_to_the_requested_archive() {
        let config = json!({"pdfGeneration":{"archive":{"attach":["source","config","data"]}}});
        let mut engine = Engine::new();
        let data: &[u8] = include_bytes!("../../../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
        engine.register_font("EB Garamond", data).unwrap();
        let doc =
            Document::book("Atlas", "en", vec![Chapter::new("temporary.md", "", "Derived text.")], config).unwrap();
        let view = engine.compose(&doc).unwrap();
        let output = |target: &str, sources: Option<ArchiveSources>| {
            let mut options = ExportOptions::default();
            options.pdf.archive_sources = sources.map(std::sync::Arc::new);
            options.pdf.conformance = Some(vec![target.into()]);
            view.export_with(Format::Pdf, &options, &CancellationToken::new(), |_| {}).unwrap()
        };
        let table = json!({"kind":"table","id":"My data","table":{"model":{"rows":[
            [{"content":"a,b"},{"content":"no","hiddenBy":{"row":0,"col":0}}],
            [{"content":"a\"b"},{"content":"line\nbreak"}]
        ]}}});
        assert_eq!(source_csv(&table).unwrap().1, "\"a,b\",\r\n\"a\"\"b\",\"line\nbreak\"\r\n");
        let originals: ArchiveSources = serde_json::from_value(json!({
            "markdown":[{"name":"East.md","text":"First."},{"name":"East.md","text":"Second."}],
            "config":{"locale":"en-GB"},"resources":[{"kind":"bitmap"},table]
        }))
        .unwrap();
        let first = output("pdfa-3u", None);
        let full = output("pdfa-3u", Some(originals.clone()));
        let body = String::from_utf8_lossy(&full.bytes);
        for name in ["East.md", "East-2.md", "My-data.csv", "postext.config.json", "/AFRelationship /Data"] {
            assert!(body.contains(name), "{name}");
        }
        assert!(!body.contains("temporary.md"));
        assert!(!full.diagnostics.iter().any(|d| d.code == "pdfaAttachmentMissing"));
        let missing = output("pdfa-4f", Some(ArchiveSources::default()));
        assert!(
            missing
                .diagnostics
                .iter()
                .any(|d| d.code == "pdfaAttachmentMissing" && d.message.contains("source, config, data"))
        );
        assert!(!String::from_utf8_lossy(&missing.bytes).contains("temporary.md"));
        let forbidden = output("pdfa-2u", Some(originals));
        assert!(!String::from_utf8_lossy(&forbidden.bytes).contains("/EmbeddedFiles"));
        let again = output("pdfa-3u", None);
        assert!(String::from_utf8_lossy(&again.bytes).contains("temporary.md"));
        assert_eq!(first.bytes, again.bytes);
    }
}
