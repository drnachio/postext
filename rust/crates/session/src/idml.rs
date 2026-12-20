//! Admission of a selected IDML. Resource paths identify staged bytes
//! and are never opened as URIs or local filesystem paths.
use crate::{
    Reply,
    commands::{bad, flag, text},
};
use postext_engine::{
    CancellationToken, Document, Error, OpenOptions, Result,
    publication::idml::{
        self, Archive, Code, Limits,
        import::{Assets, Companions, Conditions, FontFile, Layout, Options},
    },
};
use serde_json::{Value, json};
use std::{collections::BTreeMap, sync::Arc};

fn failure(e: idml::Error) -> Error {
    match e.code {
        Code::Cancelled => Error::Cancelled,
        Code::TooLarge | Code::TooManyParts => Error::Limit("IDML package"),
        Code::Indd => Error::Unsupported(e.to_string()),
        Code::UnsafePath => Error::InvalidPath(e.to_string()),
        Code::MissingPart => Error::Resource(e.to_string()),
        _ => Error::Archive(e.to_string()),
    }
}

fn limits() -> Limits {
    let project = postext_engine::Limits::default();
    Limits {
        max_archive_bytes: crate::MAX_INPUT,
        max_total_bytes: crate::MAX_INPUT,
        max_parts: project.files,
        max_part_bytes: project.file_bytes,
        ..Default::default()
    }
}

pub(super) fn members(bytes: &[u8]) -> Result<Reply> {
    let a = Archive::open_with(bytes, limits(), &CancellationToken::new()).map_err(failure)?;
    Ok(Reply::json(json!({"documents":a.documents(),"indd":a.indd(),"fonts":a.fonts()})))
}

fn policy(cmd: &Value) -> Result<Options> {
    let mut opt = Options::default();
    for k in cmd.as_object().ok_or_else(|| bad("open"))?.keys() {
        match k.as_str() {
            "op" | "version" | "kind" | "config" | "locale" | "document" | "maxPages" | "maxPasses" | "strictFonts"
            | "projectFonts" => {}
            "name" => opt.name = Some(text(cmd, k)?.to_owned()),
            "layout" => {
                opt.layout = match text(cmd, k)? {
                    "auto" => None,
                    "pages" => Some(Layout::Pages),
                    "flow" => Some(Layout::Flow),
                    _ => return Err(bad(k)),
                }
            }
            "conditions" => {
                opt.conditions = match text(cmd, k)? {
                    "when" => Conditions::When,
                    "all" => Conditions::All,
                    "visible" => Conditions::Visible,
                    _ => return Err(bad(k)),
                }
            }
            "changes" => {
                opt.reject_changes = match text(cmd, k)? {
                    "accept" => false,
                    "reject" => true,
                    _ => return Err(bad(k)),
                }
            }
            "hiddenLayers" => opt.hidden_layers = flag(cmd, k, false)?,
            "hiddenObjects" => opt.hidden_objects = flag(cmd, k, false)?,
            "pasteboard" => opt.pasteboard = flag(cmd, k, false)?,
            "nonPrinting" => opt.non_printing = flag(cmd, k, false)?,
            "masters" => opt.master_items = flag(cmd, k, true)?,
            _ => return Err(bad(k)),
        }
    }
    Ok(opt)
}

fn select<'a>(cmd: &Value, a: &'a Archive<'_>) -> Result<&'a str> {
    if cmd.get("document").is_some() {
        let name = text(cmd, "document")?;
        return a
            .documents()
            .iter()
            .find(|p| p.as_str() == name)
            .map(String::as_str)
            .ok_or_else(|| bad("document (query idmlMembers for choices)"));
    }
    match a.documents() {
        [only] => Ok(only),
        [] => Err(Error::Archive("no IDML in package".into())),
        _ => Err(bad("document (query idmlMembers for choices)")),
    }
}

pub(super) fn open(
    cmd: &Value,
    data: &[u8],
    files: &BTreeMap<String, Arc<[u8]>>,
    options: &OpenOptions,
) -> Result<(Document, Value)> {
    let mut policy = policy(cmd)?;
    policy.locale = options.locale.clone();
    let mut fonts = Vec::new();
    let mut links = BTreeMap::new();
    for (path, bytes) in files {
        let (dir, name) = path
            .split_once('/')
            .filter(|(_, name)| !name.contains('/'))
            .ok_or_else(|| Error::InvalidPath(path.clone()))?;
        match dir {
            "links" => {
                links.insert(name, bytes);
            }
            "fonts" => fonts.push(FontFile { name: name.into(), bytes: bytes.clone() }),
            _ => return Err(Error::InvalidPath(path.clone())),
        }
    }
    let resolve = |name: &str, _: &str| Ok(links.get(name).map(|p| Arc::clone(p)));
    let assets = Assets { links: Some(&resolve), fonts: &fonts };
    let cancel = CancellationToken::new();
    let limits = limits();
    let archive = Archive::open_with(data, limits, &cancel).map_err(failure)?;
    let member = select(cmd, &archive)?;
    let (book, package) = if member.is_empty() {
        let doc = idml::Document::read_with(data, limits, &cancel).map_err(failure)?;
        (doc.import_with(&policy, assets, &cancel).map_err(failure)?, None)
    } else {
        let extra = Companions { preferred: assets, fallback_links: None };
        let result = archive.import_document_with(member, &policy, limits, extra, &cancel).map_err(failure)?;
        let summary = json!({"document":member,"documents":archive.documents(),"links":result.package_links,
            "fonts":archive.fonts().len()});
        (result.book, Some(summary))
    };
    let mut details = json!({"layout":book.layout,"reason":book.reason,"report":book.report,
        "fonts":book.fonts,"missingLinks":book.missing_links});
    if let Some(v) = package {
        details["package"] = v;
    }
    let doc = book.into_project_with(options, &cancel)?;
    Ok((doc, details))
}
