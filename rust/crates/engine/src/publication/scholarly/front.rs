//! Article front matter. The tag set changes both order and permissible
//! elements. Build this only after collecting the authored body parts.
use super::{
    Finding, Options, TagSet,
    contrib::{authors, joined},
    metadata::{doi, first, list, s},
    xml::{Ids, escape, field, group, node, tag, text},
};
use serde_json::Value;

#[derive(Default)]
pub(super) struct Parts {
    pub title: String,
    pub summary: String,
    pub translations: Vec<(String, String)>,
    pub notes: String,
    pub back: String,
    pub sections: String,
}
fn missing(out: &mut Vec<Finding>, code: &'static str, message: &str, path: Option<&str>) {
    out.push(Finding { code, message: message.into(), path: path.map(str::to_owned) });
}
fn journal(j: &Value, publishing: bool, out: &mut Vec<Finding>) -> String {
    if j.is_null() {
        if publishing {
            missing(
                out,
                "missingIssn",
                "The article names no journal: the Publishing tag set needs journal-meta with a journal id and an ISSN",
                Some("article.journal"),
            );
        }
        return String::new();
    }
    let mut inner = String::new();
    for (key, v) in j["ids"].as_object().into_iter().flatten() {
        inner += &field("journal-id", s(v), &[("journal-id-type", key)]);
    }
    if inner.is_empty() {
        inner = tag("journal-id", &[("journal-id-type", "publisher-id")], escape(first(j, &["abbrev", "title"])));
    }
    inner += &node(
        "journal-title-group",
        text("journal-title", s(&j["title"]))
            + &field("abbrev-journal-title", s(&j["abbrev"]), &[("abbrev-type", "publisher")]),
    );
    if j["issn"].is_null() && publishing {
        missing(
            out,
            "missingIssn",
            "The journal has no ISSN: the Publishing tag set requires one",
            Some("article.journal.issn"),
        );
    }
    for kind in ["print", "electronic"] {
        inner += &field("issn", s(&j["issn"][kind]), &[("publication-format", kind)]);
    }
    inner += &group("publisher", text("publisher-name", s(&j["publisher"])));
    node("journal-meta", inner)
}
fn titles(a: &Value, parts: &Parts, authoring: bool, out: &mut Vec<Finding>) -> String {
    let title = if parts.title.is_empty() { escape(s(&a["title"])) } else { parts.title.to_owned() };
    if title.is_empty() {
        missing(out, "missingTitle", "The article has no title (article.title, title, or a first heading)", None);
    }
    let mut inner = node("article-title", title) + &text("subtitle", s(&a["subtitle"]));
    if !authoring {
        for (locale, t) in a["translations"].as_object().into_iter().flatten() {
            if let Some(v) = t["title"].as_str() {
                inner += &tag("trans-title-group", &[("xml:lang", locale)], text("trans-title", v));
            }
        }
        inner += &field("alt-title", s(&a["shortTitle"]), &[("alt-title-type", "running-head")]);
    }
    node("title-group", inner)
}
pub(super) fn date(name: &str, iso: &str, attrs: &[(&str, &str)]) -> String {
    if iso.is_empty() {
        return String::new();
    }
    let mut v = iso.split('-');
    let year = v.next().unwrap_or("");
    let month = v.next().unwrap_or("");
    let day = v.next().unwrap_or("");
    let mut a = attrs.to_vec();
    a.push(("iso-8601-date", iso));
    tag(name, &a, text("day", day) + &text("month", month) + &text("year", year))
}
fn imprint(a: &Value) -> String {
    let d = &a["dates"];
    let epub = s(&d["epub"]);
    let published = s(&d["published"]);
    let print = if epub.is_empty() { "electronic" } else { "print" };
    let mut v = date("pub-date", epub, &[("publication-format", "electronic"), ("date-type", "pub")])
        + &date("pub-date", published, &[("publication-format", print), ("date-type", "pub")]);
    if !a["volume"].is_null() || !a["issue"].is_null() {
        let year = first(d, &["published", "epub"]).get(..4).unwrap_or("");
        v += &date("pub-date", year, &[("publication-format", "electronic"), ("date-type", "collection")]);
    }
    if v.is_empty() {
        v += "<pub-date-not-available/>";
    }
    v += &text("volume", s(&a["volume"]));
    v += &text("issue", s(&a["issue"]));
    if a["fpage"].is_null() {
        v += &text("elocation-id", s(&a["elocation"]));
    } else {
        v += &text("fpage", s(&a["fpage"]));
        v += &text("lpage", s(&a["lpage"]));
    }
    let mut history = String::new();
    for (k, name) in [("received", "received"), ("revised", "rev-recd"), ("accepted", "accepted")] {
        history += &date("date", s(&d[k]), &[("date-type", name)]);
    }
    v + &group("history", history)
}
fn permissions(a: &Value) -> String {
    let mut v = String::new();
    let c = &a["copyright"];
    if !c.is_null() {
        let year = c["year"].as_str().unwrap_or_else(|| s(&a["dates"]["published"]).get(..4).unwrap_or(""));
        let holder = s(&c["holder"]);
        let phrase = if let Some(statement) = c["statement"].as_str() {
            statement.to_owned()
        } else if !holder.is_empty() {
            joined(&["©", year, holder], " ")
        } else {
            String::new()
        };
        v = text("copyright-statement", &phrase) + &text("copyright-year", year) + &text("copyright-holder", holder);
    }
    let license = &a["license"];
    if !license.is_null() {
        let url = s(&license["url"]);
        let kind = s(&license["type"]);
        let phrase = if let Some(t) = license["statement"].as_str() {
            t.to_owned()
        } else if kind.is_empty() {
            url.to_owned()
        } else {
            let link = if url.is_empty() { String::new() } else { format!(" ({url})") };
            format!("This is an open access article distributed under the terms of the {kind} licence{link}.")
        };
        let open = if kind.to_uppercase().starts_with("CC") { "open-access" } else { "" };
        v += &tag(
            "license",
            &[("license-type", open)],
            text("ali:license_ref", url) + &node("license-p", escape(&phrase)),
        );
    }
    group("permissions", v)
}
fn summaries(a: &Value, parts: &Parts, authoring: bool, out: &mut Vec<Finding>) -> String {
    let mut inner = if !parts.summary.is_empty() {
        node("abstract", &parts.summary)
    } else {
        group("abstract", text("p", s(&a["abstract"])))
    };
    if authoring {
        if inner.is_empty() {
            missing(
                out,
                "missingAbstract",
                "The Article Authoring tag set requires an abstract: write a :::abstract block or article.abstract",
                None,
            );
            inner = node("abstract", node("p", ""));
        }
        return inner;
    }
    for (lang, xml) in &parts.translations {
        inner += &tag("trans-abstract", &[("xml:lang", lang)], xml);
    }
    for (locale, t) in a["translations"].as_object().into_iter().flatten() {
        if let Some(value) = t["abstract"].as_str()
            && !parts.translations.iter().any(|(l, _)| l == locale)
        {
            inner += &tag("trans-abstract", &[("xml:lang", locale)], text("p", value));
        }
    }
    inner
}
fn keywords(a: &Value) -> String {
    let mut inner = String::new();
    for (lang, entry) in std::iter::once(("", a))
        .chain(a["translations"].as_object().into_iter().flatten().map(|(k, t)| (k.as_str(), t)))
    {
        let words = list(&entry["keywords"]).iter().map(|w| text("kwd", s(w))).collect::<String>();
        if !words.is_empty() {
            inner += &tag("kwd-group", &[("kwd-group-type", "author"), ("xml:lang", lang)], words);
        }
    }
    inner
}
fn recipient<'a>(authors: &'a [Value], key: &str) -> Option<&'a Value> {
    if let Some(i) = key.parse::<usize>().ok().and_then(|n| n.checked_sub(1)) {
        return authors.get(i);
    }
    authors.iter().find(|p| [s(&p["orcid"]), s(&p["email"]), s(&p["name"]["family"])].contains(&key))
}
fn funding(a: &Value, ids: &mut Ids) -> String {
    let mut awards = String::new();
    for (i, f) in list(&a["funding"]).iter().enumerate() {
        let fid = s(&f["funderId"]);
        let (kind, vocab) = if fid.contains("ror.org") {
            ("ror", "")
        } else if doi(fid).starts_with("10.") {
            ("doi", "open-funder-registry")
        } else {
            ("other", "")
        };
        let source = text("institution", s(&f["funder"]))
            + &field("institution-id", fid, &[("institution-id-type", kind), ("vocab", vocab)]);
        let mut v = node("funding-source", node("institution-wrap", source)) + &text("award-id", s(&f["award"]));
        for key in list(&f["recipients"]) {
            let Some(p) = recipient(list(&a["authors"]), s(key)) else {
                continue;
            };
            let n = &p["name"];
            let name = p["collab"].as_str().map_or_else(
                || node("name", text("surname", s(&n["family"])) + &text("given-names", s(&n["given"]))),
                escape,
            );
            v += &node("principal-award-recipient", name);
        }
        awards += &tag("award-group", &[("id", &ids.fresh(&format!("award{}", i + 1)))], v);
    }
    group("funding-group", awards)
}
pub(super) fn front(
    a: &Value,
    lang: &str,
    parts: &Parts,
    settings: &Options,
    ids: &mut Ids,
    out: &mut Vec<Finding>,
) -> String {
    let authoring = settings.tag_set == TagSet::Authoring;
    let mut v = String::new();
    if !authoring {
        for (k, t) in [("doi", "doi"), ("publisherId", "publisher-id")] {
            v += &field("article-id", s(&a[k]), &[("pub-id-type", t)]);
        }
        let subjects = list(&a["subjects"]).iter().map(|v| text("subject", s(v))).collect::<String>();
        if !subjects.is_empty() {
            v += &node("article-categories", tag("subj-group", &[("subj-group-type", "heading")], subjects));
        }
    }
    v += &titles(a, parts, authoring, out);
    let (people, notes) = authors(a, lang, authoring, settings.profile, ids);
    v += &people;
    if !authoring {
        v += &group("author-notes", notes + &parts.notes);
        v += &imprint(a);
    }
    v += &permissions(a);
    v += &summaries(a, parts, authoring, out);
    v += &keywords(a);
    v += &funding(a, ids);
    let journal =
        if authoring { String::new() } else { journal(&a["journal"], settings.tag_set == TagSet::Publishing, out) };
    node("front", journal + &node("article-meta", v))
}
