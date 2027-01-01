//! Six-dot pages for the embosser and for review. No print layout or fonts.
use crate::{
    Reply,
    commands::{bad, flag, index, text},
};
use postext_engine::{
    Error, ExportOptions, Result, Session,
    publication::braille::{self, Code, Edition, Grade, MathCode, Options, Piece, Substitution},
};
use serde::{Serialize, Serializer, ser::SerializeStruct as _};
use serde_json::{Value, json};

// Standalone queries do not open a manuscript or change the current
// revision. Bound the expansion of a user-supplied table or indentation
// before allocating rows or repeating a sign for every input cell.
fn fits(count: usize, bytes: usize) -> Result<()> {
    if count.saturating_mul(bytes) > crate::MAX_OUTPUT {
        return Err(Error::Limit("braille text"));
    }
    Ok(())
}

pub(super) fn wrap(command: &Value) -> Result<Reply> {
    let source = text(command, "text")?;
    let width = index(command, "width")?;
    let first = index(command, "first")?;
    let runover = index(command, "runover")?;
    let hyphen = text(command, "hyphen")?;
    let indent = first.max(runover).min(width).saturating_sub(1);
    fits(source.chars().count().max(1), indent.saturating_mul(3).saturating_add(hyphen.len()))?;
    let lines = braille::wrap_cells(source, width, first, runover, hyphen);
    encode(&lines)
}

fn longest(value: &Value) -> usize {
    match value {
        Value::Object(map) => map.values().map(longest).max().unwrap_or_default(),
        Value::String(s) => s.len(),
        _ => 0,
    }
}

#[derive(Serialize)]
struct Translated {
    cells: String,
    events: Vec<(&'static str, char)>,
}

pub(super) fn translate(command: &Value) -> Result<Reply> {
    let code = match text(command, "code")? {
        "ueb" => Code::Ueb,
        "es" => Code::Spanish,
        "fr" => Code::French,
        _ => return Err(bad("code")),
    };
    let grade = match index(command, "grade")? {
        1 => Grade::Uncontracted,
        2 => Grade::Contracted,
        _ => return Err(bad("grade")),
    };
    let source = command["pieces"].as_array().ok_or_else(|| bad("pieces"))?;
    let mut pieces = Vec::with_capacity(source.len());
    let mut count = 0;
    for run in source {
        if run.get("cells").is_some() && run.get("text").is_none() {
            pieces.push(Piece::Cells(text(run, "cells")?));
        } else if run.get("cells").is_none() {
            let value = text(run, "text")?;
            count += value.chars().count();
            pieces.push(Piece::Text { value, bold: flag(run, "bold", false)?, italic: flag(run, "italic", false)? });
        } else {
            return Err(bad("piece"));
        }
    }
    let table = command.get("table");
    if let Some(t) = table {
        if text(t, "id")? != code.key() || !t["letters"].is_object() || !t["digits"].is_object() {
            return Err(bad("table"));
        }
        // Allow both emphasis types plus a letter, its accents and switches.
        fits(count, longest(t).saturating_mul(12))?;
    }
    let mut events = Vec::new();
    let mut emit = |why, ch| {
        let kind = match why {
            Substitution::Untranslated => "untranslated",
            Substitution::Borrowed => "borrowed",
            Substitution::Accent => "accent",
        };
        events.push((kind, ch));
    };
    let report = flag(command, "report", false)?;
    let result =
        braille::translate_pieces_with(&pieces, code, grade, table, if report { Some(&mut emit) } else { None });
    encode(&Translated { cells: result.cells, events })
}

fn encode(reply: &impl Serialize) -> Result<Reply> {
    let bytes = serde_json::to_vec(reply).map_err(|e| Error::Export(e.to_string()))?;
    Ok(Reply { status: crate::JSON, bytes })
}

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
    encode(&Output { edition: &edition, encoded })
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
