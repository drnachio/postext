//! Six-dot pages for the embosser and for review. No print layout or fonts.
use crate::{
    Reply,
    commands::{bad, flag, text},
};
use postext_engine::{
    Error, ExportOptions, Result, Session,
    publication::braille::{Edition, Grade, MathCode, Options},
};
use serde::{Serialize, Serializer, ser::SerializeStruct as _};
use serde_json::{Value, json};

pub(super) fn pages(session: &Session, command: &Value) -> Result<Reply> {
    let mut options =
        ExportOptions { braille: Options::from_settings(&command["braille"]), ..ExportOptions::default() };
    if command.get("lang").is_some() {
        options.metadata.language = text(command, "lang")?.into();
    }
    let pef = command.get("pef");
    if let Some(meta) = pef {
        if !meta.is_object() {
            return Err(bad("pef"));
        }
        options.braille.duplex = flag(meta, "duplex", false)?;
        if meta.get("date").is_some() {
            options.metadata.date = text(meta, "date")?.into();
        }
        if meta.get("identifier").is_some() {
            options.metadata.identifier = text(meta, "identifier")?.into();
        }
    }
    let mut manuscript = session.document().manuscript()?;
    if flag(command, "suppliedCitations", false)? {
        manuscript = manuscript.with_supplied_citations()?;
    }
    let edition = if command.get("sourceId").is_some() {
        manuscript.braille_with_source_id(&options, text(command, "sourceId")?)?
    } else {
        manuscript.braille(&options)?
    };
    let encoded = if pef.is_some() {
        Emboss::Pef(edition.to_pef(&options)?)
    } else {
        Emboss::Brf(String::from_utf8(edition.to_brf()?).map_err(|_| Error::Export("expected Braille ASCII".into()))?)
    };
    let bytes = serde_json::to_vec(&Output { edition: &edition, encoded }).map_err(|e| Error::Export(e.to_string()))?;
    Ok(Reply { status: crate::JSON, bytes })
}

enum Emboss {
    Brf(String),
    Pef(String),
}

// Serialize borrowed rows directly. A PEF download already contains the
// cells, so only the number of pages needs to cross the boundary with it.
struct Output<'a> {
    edition: &'a Edition,
    encoded: Emboss,
}

impl Serialize for Output<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        let mut out = serializer.serialize_struct("BrailleResult", 6)?;
        let edition = self.edition;
        match &self.encoded {
            Emboss::Brf(text) => {
                out.serialize_field("brf", text)?;
                out.serialize_field("pages", &edition.pages)?;
            }
            Emboss::Pef(text) => {
                out.serialize_field("pef", text)?;
                out.serialize_field("pageCount", &edition.pages.len())?;
            }
        }
        let settings = &edition.settings;
        out.serialize_field(
            "settings",
            &json!({
                "code":settings.code.key(),
                "grade":if settings.grade == Grade::Contracted {2} else {1},
                "cellsPerLine":settings.cells_per_line,
                "linesPerPage":settings.lines_per_page,
                "mathCode":if settings.math_code == MathCode::Nemeth {"nemeth"} else {"latex"}
            }),
        )?;
        let warnings: Vec<_> = edition
            .diagnostics
            .iter()
            .map(|d| json!({"code":d.code.strip_prefix("braille.").unwrap_or(d.code),"message":d.message}))
            .collect();
        out.serialize_field("warnings", &warnings)?;
        out.serialize_field("title", &edition.title)?;
        out.serialize_field("lang", &edition.language)?;
        out.end()
    }
}
