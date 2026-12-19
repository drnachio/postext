//! Deterministic Crossref 5.3.1 issue and article metadata. This writer
//! produces a local document. It has no network or credential handling.
use super::{
    Record,
    contrib::joined,
    metadata::{doi, first, list, s, scalar},
    references::date_parts,
    xml::{escape, field, group, node, tag, text},
};
use crate::{CancellationToken, Error, Format, Result};
use serde_json::Value;

const NS: &[(&str, &str)] = &[
    ("xmlns", "http://www.crossref.org/schema/5.3.1"),
    ("xmlns:xsi", "http://www.w3.org/2001/XMLSchema-instance"),
    ("xmlns:jats", "http://www.ncbi.nlm.nih.gov/JATS1"),
    ("xmlns:fr", "http://www.crossref.org/fundref.xsd"),
    ("xmlns:ai", "http://www.crossref.org/AccessIndicators.xsd"),
    ("xsi:schemaLocation", "http://www.crossref.org/schema/5.3.1 https://www.crossref.org/schemas/crossref5.3.1.xsd"),
    ("version", "5.3.1"),
];

/// The submitter and explicit, repeatable revision timestamp for the batch.
#[derive(Clone, Copy, Debug)]
pub struct Deposit<'a> {
    /// Person or organization responsible for submission.
    pub name: &'a str,
    /// Address receiving the registry's validation reports.
    pub email: &'a str,
    /// Name of the registering organization.
    pub registrant: &'a str,
    /// UTC revision digits, conventionally YYYYMMDDhhmmss.
    pub timestamp: &'a str,
    /// Override the default batch identifier derived from DOI and timestamp.
    pub batch_id: Option<&'a str>,
}

fn language(a: &Value) -> &str {
    s(&a["lang"]).split('-').next().unwrap_or("")
}
fn published(a: &Value) -> &str {
    first(&a["dates"], &["published", "epub"])
}
fn date(iso: &str, accepted: bool) -> String {
    if iso.is_empty() {
        return String::new();
    }
    let mut parts = iso.split('-');
    let year = parts.next().unwrap_or("");
    let inner =
        text("month", parts.next().unwrap_or("")) + &text("day", parts.next().unwrap_or("")) + &text("year", year);
    if accepted { node("acceptance_date", inner) } else { tag("publication_date", &[("media_type", "online")], inner) }
}
fn contributors(a: &Value) -> String {
    let mut names = String::new();
    let affiliations: std::collections::BTreeMap<_, _> =
        list(&a["affiliations"]).iter().map(|f| (s(&f["id"]), f)).collect();
    for (i, author) in list(&a["authors"]).iter().enumerate() {
        let attrs = [("sequence", if i == 0 { "first" } else { "additional" }), ("contributor_role", "author")];
        if !s(&author["collab"]).is_empty() {
            names += &field("organization", s(&author["collab"]), &attrs);
            continue;
        }
        let mut place = String::new();
        for id in list(&author["affiliations"]) {
            let Some(f) = affiliations.get(s(id)) else {
                continue;
            };
            let head = text("institution_name", first(f, &["institution", "text"]))
                + &field("institution_id", s(&f["ror"]), &[("type", "ror")]);
            if head.is_empty() {
                continue;
            }
            place += &node(
                "institution",
                head + &text("institution_place", &joined(&[s(&f["city"]), s(&f["country"])], ", "))
                    + &text("institution_department", s(&f["department"])),
            );
        }
        let n = &author["name"];
        let mut inner = text("given_name", s(&n["given"]))
            + &text("surname", s(&n["family"]))
            + &text("suffix", s(&n["suffix"]))
            + &group("affiliations", place);
        if let Some(id) = author["orcid"].as_str() {
            inner += &field("ORCID", &format!("https://orcid.org/{id}"), &[("authenticated", "false")]);
        }
        names += &tag("person_name", &attrs, inner);
    }
    group("contributors", names)
}
fn funding(a: &Value) -> String {
    let mut groups = String::new();
    for f in list(&a["funding"]) {
        let assertion = |name: &str, xml: String| tag("fr:assertion", &[("name", name)], xml);
        let mut funder = escape(s(&f["funder"]));
        let id = s(&f["funderId"]);
        if !id.is_empty() {
            let url = if id.starts_with("10.") { format!("https://doi.org/{id}") } else { id.to_owned() };
            funder += &assertion("funder_identifier", escape(&url));
        }
        let mut v = assertion("funder_name", funder);
        if !s(&f["award"]).is_empty() {
            v += &assertion("award_number", escape(s(&f["award"])));
        }
        groups += &assertion("fundgroup", v);
    }
    let mut out = if groups.is_empty() { String::new() } else { tag("fr:program", &[("name", "fundref")], groups) };
    let url = s(&a["license"]["url"]);
    if !url.is_empty() {
        out += &tag(
            "ai:program",
            &[("name", "AccessIndicators")],
            field("ai:license_ref", url, &[("applies_to", "vor"), ("start_date", published(a))]),
        );
    }
    out
}
fn citation(item: &Value, i: usize) -> String {
    let journal = s(&item["type"]).starts_with("article");
    let title = s(&item["title"]);
    let container = s(&item["container-title"]);
    let mut v = if journal {
        text("journal_title", container)
    } else {
        text("volume_title", if container.is_empty() { title } else { container })
    };
    let author = first(&item["author"][0], &["literal", "family"]);
    let page = scalar(&item["page"]);
    v += &text("author", author);
    v += &text("volume", &scalar(&item["volume"]));
    v += &text("issue", &scalar(&item["issue"]));
    v += &text("first_page", page.split(['-', '–', '—']).next().unwrap_or("").trim());
    v += &text("cYear", &date_parts(&item["issued"])[0]);
    v += &text("doi", doi(s(&item["DOI"])));
    v += &text("isbn", &scalar(&item["ISBN"]));
    if journal || !container.is_empty() {
        v += &text("article_title", title);
    }
    if v.is_empty() {
        v = text("unstructured_citation", first(item, &["title", "id"]));
    }
    tag("citation", &[("key", &format!("ref{}", i + 1))], v)
}
fn article(record: &Record, url: &str, stamp: &str, cancel: &CancellationToken, limit: usize) -> Result<String> {
    let a = &record.metadata;
    let mut xml =
        node("titles", text("title", s(&a["title"])) + &text("subtitle", s(&a["subtitle"]))) + &contributors(a);
    let mut paragraphs = String::new();
    for p in &record.abstract_text {
        paragraphs += &text("jats:p", p);
    }
    xml += &group("jats:abstract", paragraphs);
    xml += &date(if published(a).is_empty() { &stamp[..4] } else { published(a) }, false);
    xml += &date(s(&a["dates"]["accepted"]), true);
    if !s(&a["fpage"]).is_empty() {
        xml += &node("pages", text("first_page", s(&a["fpage"])) + &text("last_page", s(&a["lpage"])));
    } else {
        xml += &group(
            "publisher_item",
            field("item_number", s(&a["elocation"]), &[("item_number_type", "article_number")]),
        );
    }
    xml += &funding(a);
    xml += &node("doi_data", text("doi", s(&a["doi"])) + &text("resource", url));
    let mut refs = String::new();
    for (i, r) in record.references.iter().enumerate() {
        cancel.check()?;
        refs += &citation(r, i);
        if refs.len() > limit {
            return Err(Error::Limit("publication bytes"));
        }
    }
    xml += &group("citation_list", refs);
    Ok(tag("journal_article", &[("publication_type", "full_text"), ("language", language(a))], xml))
}
fn identifier(doi: &str, timestamp: &str) -> String {
    let mut id = String::new();
    let mut separator = false;
    for c in doi.chars() {
        if c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-') {
            id.push(c);
            separator = false;
        } else if !separator {
            id.push('-');
            separator = true;
        }
    }
    format!("{id}-{timestamp}")
}

/// Produce XML for an article or ordered journal issue. Each tuple pairs a
/// JATS record with its landing page URL. Enforce one journal, volume and
/// issue, using the earliest publication date for the issue. No upload is made.
pub fn crossref_deposit(
    items: &[(&Record, &str)],
    options: &Deposit<'_>,
    max_bytes: usize,
    cancel: &CancellationToken,
) -> Result<String> {
    cancel.check()?;
    let Some((r, _)) = items.first() else {
        return Err(Error::Export("The deposit holds no article".into()));
    };
    if !options.timestamp.bytes().all(|v| v.is_ascii_digit()) || !(8..=20).contains(&options.timestamp.len()) {
        return Err(Error::Export("Expected a numeric Crossref timestamp".into()));
    }
    let a = &r.metadata;
    let j = &a["journal"];
    let mut earliest = None;
    for (record, url) in items {
        cancel.check()?;
        let other = &record.metadata;
        if record.format != Format::Jats || s(&other["doi"]).is_empty() {
            return Err(Error::Export("The article has no DOI to deposit (article.doi)".into()));
        }
        if j.is_null() {
            return Err(Error::Export("The article names no journal (article.journal)".into()));
        }
        if !other["journal"].is_null() && other["journal"]["title"] != j["title"] {
            return Err(Error::Export("The articles belong to different journals".into()));
        }
        if other["volume"] != a["volume"] || other["issue"] != a["issue"] {
            return Err(Error::Export("The articles belong to different issues".into()));
        }
        if url.trim().is_empty() {
            return Err(Error::Export("The article needs a landing page URL".into()));
        }
        let d = published(other);
        if !d.is_empty() && earliest.is_none_or(|old| d < old) {
            earliest = Some(d);
        }
    }
    let id = options.batch_id.map_or_else(|| identifier(s(&a["doi"]), options.timestamp), str::to_owned);
    let head = node(
        "head",
        text("doi_batch_id", &id)
            + &text("timestamp", options.timestamp)
            + &node("depositor", text("depositor_name", options.name) + &text("email_address", options.email))
            + &text("registrant", options.registrant),
    );
    let mut meta = text("full_title", s(&j["title"])) + &text("abbrev_title", s(&j["abbrev"]));
    for medium in ["print", "electronic"] {
        meta += &field("issn", s(&j["issn"][medium]), &[("media_type", medium)]);
    }
    let mut journal = tag("journal_metadata", &[("language", language(a))], meta);
    let issue = group("journal_volume", text("volume", &scalar(&a["volume"]))) + &text("issue", &scalar(&a["issue"]));
    if !issue.is_empty() {
        journal += &node("journal_issue", date(earliest.unwrap_or(""), false) + &issue);
    }
    for (r, url) in items {
        journal += &article(r, url, options.timestamp, cancel, max_bytes)?;
        if journal.len() > max_bytes {
            return Err(Error::Limit("publication bytes"));
        }
    }
    let batch = tag("doi_batch", NS, head + &node("body", node("journal", journal)));
    let out = format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n{batch}\n");
    if out.len() > max_bytes {
        return Err(Error::Limit("publication bytes"));
    }
    Ok(out)
}
