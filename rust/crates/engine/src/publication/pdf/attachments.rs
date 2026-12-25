use super::{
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
fn csv(table: &Table) -> String {
    let mut out = String::new();
    let mut cells = table.cells.iter().peekable();
    for row in 0..table.rows {
        for col in 0..table.columns {
            if col > 0 {
                out.push(',')
            }
            if let Some(c) = cells.next_if(|cell| cell.row == row && cell.column == col) {
                let field = &c.content;
                if field.contains(['"', ',', '\r', '\n']) {
                    out.push('"');
                    out.push_str(&field.replace('"', "\"\""));
                    out.push('"');
                } else {
                    out.push_str(field)
                }
            }
        }
        out.push_str("\r\n");
    }
    out
}
struct Files<'a> {
    file: &'a mut File,
    list: BTreeMap<String, Ref>,
    date: String,
    cancel: &'a CancellationToken,
}
impl Files<'_> {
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
    if target.source {
        for (i, c) in doc.chapters().enumerate() {
            let mut filename = safe(&c.file);
            if filename.is_empty() {
                filename = format!("chapter-{}.md", i + 1)
            }
            f.attach(filename, "Markdown source", "text/markdown", c.source.text().as_bytes())?;
        }
    }
    if target.config {
        let authored = &doc.manifest()["config"];
        let config = if authored.is_object() { authored } else { doc.config() };
        let mut bytes = serde_json::to_vec_pretty(config).map_err(|e| crate::Error::Export(e.to_string()))?;
        bytes.push(b'\n');
        f.attach("postext.config.json".into(), "Postext configuration", "application/json", &bytes)?;
    }
    if target.tables {
        let n = f.list.len();
        for item in &book.items {
            let read = item.read;
            if let Some(Object::Table(table)) = read.first.object.as_deref()
                && table.rows > 0
            {
                let key = read.first.anchor.as_deref().unwrap_or(&item.key);
                let mut id = safe(key);
                if id.is_empty() {
                    id = "table".into()
                }
                f.attach(
                    format!("{id}.csv"),
                    &format!("Data of table {key}"),
                    "text/csv",
                    csv(table.entire()).as_bytes(),
                )?;
            }
        }
        if n == f.list.len() {
            log.push(Diagnostic::warning("pdfaAttachmentMissing", "no table data to attach"))
        }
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
