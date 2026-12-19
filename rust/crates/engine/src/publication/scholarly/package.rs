use super::{
    Package, Record,
    xml::{attr, tag, text},
};
use crate::{CancellationToken, Error, Result, publication::container::Container};

fn item(kind: &str, href: &str, mime: &str, description: &str) -> String {
    tag(
        "item",
        &[("item-type", kind)],
        text("item-description", description) + &tag("instance", &[("media-type", mime), ("xlink:href", href)], ""),
    )
}
fn manifest(record: &Record, name: &str, pdf: bool) -> String {
    let mut list =
        vec![item("article-metadata", &format!("content/{name}.xml"), "application/xml", "Article in JATS XML")];
    if pdf {
        list.push(item("manuscript", &format!("content/{name}.pdf"), "application/pdf", "Typeset article"));
    }
    for file in &record.assets {
        list.push(item("figure", &format!("content/{}", file.name), file.mime, ""));
    }
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<manifest xmlns=\"https://manuscriptexchange.org/schema/manifest\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" manifest-version=\"1\">\n  {}\n</manifest>\n",
        list.join("\n  ")
    )
}
fn filename(name: &str) -> &str {
    name.rsplit('/').next().unwrap_or(name)
}
fn flat(record: &Record) -> String {
    let mut out = String::with_capacity(record.xml.len());
    let mut rest = record.xml.as_str();
    let prefix = "xlink:href=\"";
    let paths: std::collections::BTreeMap<_, _> =
        record.assets.iter().map(|f| (attr(&f.name), attr(filename(&f.name)))).collect();
    while let Some((head, tail)) = rest.split_once(prefix) {
        out.push_str(head);
        out.push_str(prefix);
        let Some((v, end)) = tail.split_once('"') else {
            rest = tail;
            break;
        };
        out.push_str(paths.get(v).map_or(v, String::as_str));
        out.push('"');
        rest = end;
    }
    out.push_str(rest);
    out
}
pub(super) fn write(
    record: &Record,
    kind: Package,
    name: &str,
    pdf: Option<&[u8]>,
    max_bytes: usize,
    cancel: &CancellationToken,
) -> Result<Vec<u8>> {
    cancel.check()?;
    if name.is_empty()
        || matches!(name, "." | "..")
        || name.contains(['/', ':', '\\'])
        || name.contains(char::is_control)
    {
        return Err(Error::InvalidPath(name.to_owned()));
    }
    let mut zip = Container::new(max_bytes)?.with_date((20 << 9) + 33);
    let prefix = if kind == Package::Meca { "content/" } else { "" };
    if kind == Package::Meca {
        zip.add("manifest.xml", manifest(record, name, pdf.is_some()), 6)?;
    }
    let file = format!("{prefix}{name}.xml");
    if kind == Package::Pmc {
        zip.add(&file, flat(record), 6)?;
    } else {
        zip.add(&file, &record.xml, 6)?;
    }
    if let Some(pdf) = pdf {
        cancel.check()?;
        zip.add(&format!("{prefix}{name}.pdf"), pdf, 6)?;
    }
    for file in &record.assets {
        cancel.check()?;
        super::validate_path(&file.name)?;
        let relative = if kind == Package::Pmc { filename(&file.name) } else { &file.name };
        zip.add(&format!("{prefix}{relative}"), &file.bytes, 6)?;
    }
    zip.finish(cancel)
}
