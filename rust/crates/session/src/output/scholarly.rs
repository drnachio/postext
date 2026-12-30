//! Decode scholarly delivery choices without interpreting editorial rules.
use crate::commands::{bad, text};
use postext_engine::{
    CancellationToken, Companion, Error, ExportOptions, Format, Publication, Result, Session,
    publication::scholarly::{self, Deposit, Package},
};
use serde::Serialize;
use serde_json::Value;

#[derive(Serialize)]
struct Warning<'a> {
    code: &'a str,
    message: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    path: Option<&'a str>,
}

// Binary companions remain on the host and are read by index, just as
// for export. Serialize references and XML by borrowing the Rust record.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Structured<'a> {
    xml: &'a str,
    metadata: &'a Value,
    references: &'a [Value],
    abstract_text: &'a [String],
    asset_ids: &'a [String],
    warnings: Vec<Warning<'a>>,
}

fn record_bytes(record: &scholarly::Record) -> Result<Vec<u8>> {
    let report = Structured {
        xml: &record.xml,
        metadata: &record.metadata,
        references: &record.references,
        abstract_text: &record.abstract_text,
        asset_ids: &record.asset_ids,
        warnings: record
            .findings
            .iter()
            .map(|f| Warning { code: f.code, message: &f.message, path: f.path.as_deref() })
            .collect(),
    };
    serde_json::to_vec(&report).map_err(|e| Error::Export(e.to_string()))
}

pub(super) fn export(
    session: &Session,
    format: Format,
    mut options: ExportOptions,
    command: &Value,
    token: &CancellationToken,
    prepared: &mut Option<Box<scholarly::Prepared>>,
) -> Result<Publication> {
    if !matches!(format, Format::Jats | Format::Bits) {
        return Err(bad("scholarly format"));
    }
    let structured = command["op"] == "scholarlyRecord";
    let defaults = Value::Object(Default::default());
    let v = command.get("scholarly").unwrap_or(&defaults);
    let s = &mut options.scholarly;
    if structured {
        s.language = command.get("lang").map(|_| text(command, "lang").map(str::to_owned)).transpose()?;
        s.omit_implicit_title = crate::commands::flag(command, "omitImplicitTitle", false)?;
    }
    let mut package: Option<Package> = None;
    let mut name = None;
    let mut crossref = None;
    let mut with_pdf = false;
    for (key, value) in v.as_object().ok_or_else(|| bad("scholarly"))? {
        let get = || value.as_str().ok_or_else(|| bad(key));
        match key.as_str() {
            "tagSet" if format == Format::Jats => s.tag_set = get()?.parse()?,
            "version" if format == Format::Jats => s.jats_version = get()?.parse()?,
            "version" => s.bits_version = get()?.parse()?,
            "profile" if format == Format::Jats => s.profile = get()?.parse()?,
            "math" => s.math = get()?.parse()?,
            "references" => s.references = get()?.parse()?,
            "citationStyle" => s.reference_style = get()?.parse()?,
            "figureFormat" => s.figure_format = get()?.parse()?,
            "assetDir" => s.asset_dir = get()?.into(),
            "package" => package = Some(get()?.parse()?),
            "packageName" => name = Some(get()?),
            "withPdf" => with_pdf = value.as_bool().ok_or_else(|| bad(key))?,
            "crossref" if format == Format::Jats => crossref = Some(value),
            _ => return Err(bad(key)),
        }
    }
    if name.is_some() && package.is_none() {
        return Err(bad("packageName requires package"));
    }
    if structured && (package.is_some() || with_pdf || crossref.is_some()) {
        return Err(bad("scholarly delivery requires export"));
    }
    let record = if structured && crate::commands::flag(command, "hostFigures", false)? {
        let plan = prepared.take().ok_or_else(|| bad("prepare figures first"))?;
        plan.write(format, &options, token)?
    } else {
        let source = match session.snapshot() {
            Some(view) => view.manuscript(),
            None => session.document().manuscript()?,
        };
        let source = if structured && crate::commands::flag(command, "suppliedCitations", false)? {
            source.with_supplied_citations()?
        } else {
            source
        };
        source.scholarly(format, &options)?
    };
    let report = structured.then(|| record_bytes(&record)).transpose()?;
    let limit = options.max_bytes;
    let extra = if let Some(c) = crossref {
        let deposit = Deposit {
            name: text(c, "name")?,
            email: text(c, "email")?,
            registrant: text(c, "registrant")?,
            timestamp: text(c, "timestamp")?,
            batch_id: c.get("batchId").map(|_| text(c, "batchId")).transpose()?,
        };
        let xml = scholarly::crossref_deposit(&[(&record, text(c, "resourceUrl")?)], &deposit, limit, token)?;
        Some(Companion { name: "crossref.xml".into(), mime: "application/xml", bytes: xml.into_bytes() })
    } else {
        None
    };
    let name = name.unwrap_or(if format == Format::Jats { "article" } else { "book" });
    let pdf = if with_pdf {
        Some(crate::commands::view(session)?.export_with(Format::Pdf, &options, token, |_| {})?)
    } else {
        None
    };
    let archive = if let Some(mode) = package {
        Some(record.package(mode, name, pdf.as_ref().map(|p| p.bytes.as_slice()), limit, token)?)
    } else {
        None
    };
    let mut result = record.into_publication();
    if let Some(bytes) = report {
        result.bytes = bytes;
    }
    if let Some(zip) = archive {
        result.bytes = zip;
        result.files.clear();
    }
    if let Some(pdf) = pdf {
        result.diagnostics.extend(pdf.diagnostics);
        if package.is_none() {
            result.files.push(Companion { name: format!("{name}.pdf"), mime: Format::Pdf.mime(), bytes: pdf.bytes });
        }
    }
    if let Some(file) = extra {
        if result.files.iter().any(|f| f.name == file.name) {
            return Err(Error::InvalidPath(file.name));
        }
        result.files.push(file);
    }
    let mut budget = limit.checked_sub(result.bytes.len()).ok_or(Error::Limit("publication bytes"))?;
    for f in &result.files {
        budget = budget.checked_sub(f.bytes.len()).ok_or(Error::Limit("publication bytes"))?;
    }
    Ok(result)
}
