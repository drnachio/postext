//! Resolve editable metadata before generating XML. Identifiers remain
//! visible even if a check digit is wrong. Never invent journal identifiers.
use super::Finding;
pub(super) use crate::article::{clear_url, doi, first, list, person, s, scalar, strings};
use crate::article::{own_doi, selected, set, yes};
use serde_json::{Value, json};
use std::collections::BTreeSet;

fn copy(a: &Value, b: &mut Value, keys: &[&str]) {
    for key in keys {
        set(b, key, scalar(&a[*key]));
    }
}
/// A value of the `article` key that is not what it should be.
#[derive(Debug)]
pub(crate) struct Issue {
    /// What is wrong, in one word.
    pub code: &'static str,
    /// Its key: `article.authors.0.orcid`.
    pub path: String,
    /// The value as read, when there is one.
    pub value: Option<String>,
    /// What is wrong.
    pub message: String,
}
fn warn(out: &mut Vec<Issue>, code: &'static str, path: impl AsRef<str>, value: &str, message: impl Into<String>) {
    let value = Some(value.to_owned()).filter(|v| !v.is_empty());
    out.push(Issue { code, path: format!("article.{}", path.as_ref()), value, message: message.into() });
}
pub(super) fn doi_ok(t: &str) -> bool {
    t.strip_prefix("10.").and_then(|v| v.split_once('/')).is_some_and(|(p, s)| {
        (4..=9).contains(&p.len())
            && p.bytes().all(|c| c.is_ascii_digit())
            && !s.is_empty()
            && !s.contains(char::is_whitespace)
    })
}
pub(super) fn email_ok(t: &str) -> bool {
    !t.contains(char::is_whitespace)
        && t.split_once('@').is_some_and(|(name, host)| {
            !name.is_empty()
                && !host.contains('@')
                && host.rsplit_once('.').is_some_and(|(a, b)| !a.is_empty() && !b.is_empty())
        })
}
fn digit(n: u32) -> u8 {
    if n == 10 { b'X' } else { b'0' + n as u8 }
}
pub(super) fn orcid_ok(t: &str) -> bool {
    let code = t.replace('-', "");
    let digits = code.as_bytes();
    if digits.len() != 16 || !digits[..15].iter().all(u8::is_ascii_digit) {
        return false;
    }
    let total = digits[..15].iter().fold(0u32, |a, d| (a + u32::from(d - b'0')) * 2);
    digits[15] == digit((12 - total % 11) % 11)
}
pub(super) fn issn_ok(t: &str) -> bool {
    if t.len() != 9 || t.as_bytes()[4] != b'-' {
        return false;
    }
    let code = t.replace('-', "");
    let digits = code.as_bytes();
    if digits.len() != 8 || !digits[..7].iter().all(u8::is_ascii_digit) {
        return false;
    }
    let sum = digits[..7].iter().zip((2..=8).rev()).map(|(d, w)| u32::from(d - b'0') * w).sum::<u32>();
    digits[7] == digit((11 - sum % 11) % 11)
}
pub(super) fn valid_date(date: &str) -> bool {
    matches!(date.len(), 4 | 7 | 10)
        && date.bytes().enumerate().all(|(i, c)| if i == 4 || i == 7 { c == b'-' } else { c.is_ascii_digit() })
}
pub(super) fn license_url(t: &str) -> String {
    let ty = t.trim().to_ascii_lowercase();
    match ty.as_str() {
        "cc0" | "cc0-1.0" => "https://creativecommons.org/publicdomain/zero/1.0/".into(),
        "cc-by-4.0" | "cc-by-sa-4.0" | "cc-by-nc-4.0" | "cc-by-nc-sa-4.0" | "cc-by-nd-4.0" | "cc-by-nc-nd-4.0" => {
            format!("https://creativecommons.org/licenses/{}/4.0/", &ty[3..ty.len() - 4])
        }
        _ => String::new(),
    }
}
pub(super) fn credit(role: &str) -> &'static str {
    match role {
        "conceptualization" => "Conceptualization",
        "data-curation" => "Data curation",
        "formal-analysis" => "Formal analysis",
        "funding-acquisition" => "Funding acquisition",
        "investigation" => "Investigation",
        "methodology" => "Methodology",
        "project-administration" => "Project administration",
        "resources" => "Resources",
        "software" => "Software",
        "supervision" => "Supervision",
        "validation" => "Validation",
        "visualization" => "Visualization",
        "writing-original-draft" => "Writing – original draft",
        "writing-review-editing" => "Writing – review & editing",
        _ => "",
    }
}
fn affiliations(a: &Value, out: &mut Vec<Issue>) -> Vec<Value> {
    let mut result = Vec::new();
    for (i, v) in list(&a["affiliations"]).iter().enumerate() {
        if !v.is_string() && !v.is_object() {
            continue;
        }
        let mut f = json!({"id":format!("aff{}",i+1)});
        if v.is_string() {
            set(&mut f, "text", s(v));
        }
        copy(v, &mut f, &["id", "text", "department", "institution", "city", "country", "ror"]);
        let ror = s(&f["ror"]);
        if !ror.is_empty()
            && !ror.strip_prefix("https://ror.org/0").is_some_and(|p| {
                p.len() == 8
                    && p.bytes().enumerate().all(|(i, b)| b.is_ascii_digit() || (i < 6 && b.is_ascii_lowercase()))
            })
        {
            warn(
                out,
                "ror",
                format!("affiliations.{i}.ror"),
                ror,
                format!("\"{ror}\" is not a ROR id (https://ror.org/0xxxxxxNN)"),
            );
        }
        result.push(f);
    }
    result
}
fn authors(a: &Value, fm: &Value, affs: &[Value], out: &mut Vec<Issue>) -> Vec<Value> {
    let known: BTreeSet<_> = affs.iter().map(|f| s(&f["id"])).collect();
    let mut authors = Vec::new();
    for (i, v) in list(&a["authors"]).iter().enumerate() {
        let collab = scalar(&v["collab"]);
        let Some(name) =
            person(selected(&v["name"], v)).or_else(|| (!collab.is_empty()).then(|| json!({"family":collab})))
        else {
            warn(out, "shape", format!("authors.{i}"), "", "an author needs a name or collab");
            continue;
        };
        let ids = strings(selected(&v["affiliations"], &v["affiliation"]));
        for id in &ids {
            if !known.contains(id.as_str()) {
                warn(
                    out,
                    "affiliationUndeclared",
                    format!("authors.{i}.affiliations"),
                    id,
                    format!("affiliation \"{id}\" is not declared in article.affiliations"),
                );
            }
        }
        let mut roles = Vec::new();
        for r in strings(selected(&v["roles"], &v["role"])) {
            let mut k = r
                .to_lowercase()
                .split(|c: char| c.is_whitespace() || matches!(c, '_' | '&' | '-'))
                .filter(|part| !part.is_empty())
                .collect::<Vec<_>>()
                .join("-");
            k = match k.as_str() {
                "writing-review-and-editing" => "writing-review-editing".into(),
                "writing-original-draft-preparation" => "writing-original-draft".into(),
                _ => k,
            };
            if credit(&k).is_empty() {
                warn(out, "creditRole", format!("authors.{i}.roles"), &r, format!("\"{r}\" is not a CRediT role"));
            } else {
                roles.push(k);
            }
        }
        let mut author = json!({"name":name,"roles":roles,"affiliations":ids});
        set(&mut author, "collab", collab);
        let id = scalar(&v["orcid"]);
        let hosts = ["http://orcid.org/", "https://orcid.org/", "http://www.orcid.org/", "https://www.orcid.org/"];
        let id = clear_url(&id, &hosts);
        if !id.is_empty() && !orcid_ok(&id.to_uppercase()) {
            warn(
                out,
                "orcid",
                format!("authors.{i}.orcid"),
                id,
                format!("\"{id}\" is not a valid ORCID iD (format or check digit)"),
            );
        }
        set(&mut author, "orcid", id.to_uppercase());
        let email = scalar(&v["email"]);
        if !email.is_empty() && !email_ok(&email) {
            warn(out, "email", format!("authors.{i}.email"), &email, format!("\"{email}\" is not an e-mail address"));
        }
        set(&mut author, "email", email);
        if yes(&v["corresponding"]) {
            author["corresponding"] = true.into();
        }
        if yes(&v["equalContrib"]) || yes(&v["equal-contrib"]) {
            author["equalContrib"] = true.into();
        }
        authors.push(author);
    }
    if authors.is_empty() {
        for n in strings(&fm["author"]) {
            if let Some(name) = person(&Value::String(n)) {
                authors.push(json!({"name":name,"roles":[],"affiliations":[]}));
            }
        }
    }
    authors
}
fn journal(v: &Value, out: &mut Vec<Issue>) -> Value {
    let mut j = json!({"title":s(v)});
    copy(v, &mut j, &["title", "abbrev", "publisher"]);
    if let Some(ids) = v["ids"].as_object() {
        let mut keys = json!({});
        for (k, v) in ids {
            set(&mut keys, k, scalar(v));
        }
        j["ids"] = keys;
    }
    let mut issn = json!({});
    set(&mut issn, "print", scalar(&v["issn"]));
    copy(&v["issn"], &mut issn, &["print", "electronic"]);
    for key in ["print", "electronic"] {
        let num = s(&issn[key]);
        if !num.is_empty() && !issn_ok(num) {
            warn(out, "issn", format!("journal.issn.{key}"), num, format!("\"{num}\" is not a valid ISSN (NNNN-NNNC)"));
        }
    }
    if s(&j["title"]).is_empty() {
        warn(out, "shape", "journal.title", "", "journal needs a title");
    }
    if issn != json!({}) {
        j["issn"] = issn;
    }
    j
}
fn publication_data(a: &Value, fm: &Value, result: &mut Value, out: &mut Vec<Issue>) {
    let mut dates = json!({});
    for key in ["received", "revised", "accepted", "published", "epub"] {
        let d = scalar(&a["dates"][key]);
        if d.is_empty() {
            continue;
        }
        if valid_date(&d) {
            dates[key] = d.into();
        } else {
            warn(out, "date", format!("dates.{key}"), &d, format!("\"{d}\" is not an ISO date (YYYY-MM-DD)"));
        }
    }
    let date = scalar(&fm["publishDate"]);
    if dates["published"].is_null() && valid_date(&date) {
        dates["published"] = date.into();
    }
    result["dates"] = dates;
    let bare = own_doi(a, &fm["doi"]);
    if !bare.is_empty() && !doi_ok(&bare) {
        warn(out, "doi", "doi", &bare, format!("\"{bare}\" is not a DOI (10.prefix/suffix)"));
    }
    set(result, "doi", bare);
    if a["journal"].is_object() || a["journal"].is_string() {
        result["journal"] = journal(&a["journal"], out);
    }
    let lic = &a["license"];
    let mut l = json!({});
    if lic.is_string() {
        let url = s(lic).starts_with("http:") || s(lic).starts_with("https:");
        set(&mut l, if url { "url" } else { "type" }, s(lic));
    }
    copy(lic, &mut l, &["type", "url", "statement"]);
    if l["url"].is_null() {
        let url = license_url(s(&l["type"]));
        set(&mut l, "url", url);
    }
    if l != json!({}) {
        result["license"] = l;
    }
    let mut c = json!({});
    set(&mut c, "statement", s(&a["copyright"]));
    copy(&a["copyright"], &mut c, &["holder", "year", "statement"]);
    if c != json!({}) {
        result["copyright"] = c;
    }
}

/// Resolve the editable article front matter, including fallback keys from
/// the first chapter. The returned identifiers are normalized for deposit.
pub fn article_metadata(front: &Value) -> (Value, Vec<Finding>) {
    let (result, issues) = read(front);
    let mut out = Vec::new();
    if front["article"].is_null() || front["article"] == false {
        out.push(Finding {
            code: "noArticleMetadata",
            message:
                "The front matter has no \x60article\x60 key: the JATS front is written from the title and author alone"
                    .into(),
            path: None,
        });
    }
    out.extend(issues.into_iter().map(|i| Finding { code: "articleMetadata", message: i.message, path: Some(i.path) }));
    (result, out)
}

/// The article of some front matter, and what is wrong in it.
pub(crate) fn read(front: &Value) -> (Value, Vec<Issue>) {
    let a = &front["article"];
    let mut out = Vec::new();
    if !a.is_null() && a != false && !a.is_object() {
        out.push(Issue {
            code: "shape",
            path: "article".into(),
            value: None,
            message: "article must be a map of fields".into(),
        });
    }
    let affs = affiliations(a, &mut out);
    let authors = authors(a, front, &affs, &mut out);
    let mut result = json!({"type":"research-article","authors":authors,"affiliations":affs,
        "subjects":strings(&a["subjects"]),"keywords":strings(selected(&a["keywords"],&front["keywords"]))});
    copy(front, &mut result, &["title", "subtitle"]);
    set(&mut result, "abstract", first(front, &["abstract", "description"]));
    copy(
        a,
        &mut result,
        &[
            "type",
            "title",
            "subtitle",
            "shortTitle",
            "abstract",
            "lang",
            "volume",
            "issue",
            "fpage",
            "lpage",
            "elocation",
            "publisherId",
        ],
    );
    publication_data(a, front, &mut result, &mut out);
    let mut trans = json!({});
    if let Some(table) = a["translations"].as_object() {
        for (k, t) in table.iter().filter(|(_, t)| t.is_object()) {
            let mut v = json!({});
            copy(t, &mut v, &["title", "abstract"]);
            if !t["keywords"].is_null() {
                v["keywords"] = json!(strings(&t["keywords"]));
            }
            trans[k] = v;
        }
    }
    result["translations"] = trans;
    let mut funding = vec![];
    for f in list(&a["funding"]) {
        let mut grant = json!({});
        set(&mut grant, "funder", s(f));
        copy(f, &mut grant, &["funder", "funderId", "award"]);
        if grant["funder"].is_null() {
            continue;
        }
        if !f["recipients"].is_null() {
            grant["recipients"] = json!(strings(&f["recipients"]));
        }
        funding.push(grant);
    }
    result["funding"] = funding.into();
    (result, out)
}
