use super::super::{
    contrib::{self, joined, person_xml},
    document::Writer,
    front::date,
    metadata::{first, license_url, list, person, s, scalar, strings, valid_date},
    xml::{escape, field, group, node, tag, text},
};
use serde_json::{Value, json};
use std::collections::BTreeSet;

fn isbn(v: &str) -> bool {
    let clean: Vec<_> = v.bytes().filter(|b| !b.is_ascii_whitespace() && *b != b'-').collect();
    let mut total = 0usize;
    for (i, c) in clean.iter().enumerate() {
        let n = match c {
            b'0'..=b'9' => usize::from(c - b'0'),
            b'X' | b'x' if clean.len() == 10 && i == 9 => 10,
            _ => return false,
        };
        total += n * if clean.len() == 10 {
            10 - i
        } else if i % 2 == 0 {
            1
        } else {
            3
        };
    }
    (clean.len() == 10 && total.is_multiple_of(11))
        || (clean.len() == 13 && (clean.starts_with(b"978") || clean.starts_with(b"979")) && total.is_multiple_of(10))
}
fn imprint(fm: &Value, config: &Value, lang: &str, fallback: &str) -> Value {
    let mut v = json!({"lang":lang});
    for k in ["title", "subtitle", "publisher", "doi", "edition", "license"] {
        let value = scalar(&fm[k]);
        if !value.is_empty() {
            v[k] = value.into();
        }
    }
    if v["title"].is_null() {
        v["title"] = fallback.trim().into();
    }
    for (k, keys) in [
        ("publisherLocation", ["publisherLocation", "place"]),
        ("copyright", ["copyright", "rights"]),
        ("abstract", ["description", "abstract"]),
    ] {
        let field = first(fm, &keys);
        if !field.is_empty() {
            v[k] = field.into();
        }
    }
    let raw = scalar(fm.get("publishDate").unwrap_or(&fm["date"]));
    if let Some(iso) = [10, 7, 4].into_iter().find_map(|i| raw.get(..i).filter(|s| valid_date(s))) {
        v["date"] = iso.into();
    }
    let mut people = vec![];
    for kind in ["author", "editor", "translator", "illustrator"] {
        for key in [kind.to_owned(), format!("{kind}s")] {
            for author in list(&fm[key]) {
                let name = if author.is_object() {
                    let v = first(author, &["name", "literal"]);
                    if v.is_empty() { joined(&[s(&author["given"]), s(&author["family"])], " ") } else { v.to_owned() }
                } else {
                    scalar(author)
                };
                if !name.is_empty() {
                    people.push(json!({"name":name,"type":kind}));
                }
            }
        }
    }
    v["contributors"] = people.into();
    let mut seen = BTreeSet::new();
    let mut numbers = Vec::new();
    let mut add = |value: String, format: &str, version: &str| {
        if value.is_empty() || !seen.insert(value.clone()) {
            return;
        }
        let mut row = json!({"value":value});
        if !format.is_empty() {
            row["format"] = format.into();
        }
        if !version.is_empty() {
            row["version"] = version.into();
        }
        numbers.push(row);
    };
    for key in ["isbn", "eisbn"] {
        for n in list(&fm[key]) {
            add(scalar(n), if key == "eisbn" { "electronic" } else { "" }, "");
        }
    }
    for n in list(&config["production"]["versions"]) {
        add(scalar(&n["isbn"]), "print", s(&n["name"]));
    }
    v["isbns"] = numbers.into();
    let collection = &config["production"]["collection"];
    if let Some(name) = collection["name"].as_str() {
        v["collection"] = json!({"title":name});
        if !collection["isbn"].is_null() {
            v["collection"]["isbn"] = scalar(&collection["isbn"]).into();
        }
    }
    let kw = &fm["keywords"];
    let terms = if s(kw).contains([';', '\n']) {
        s(kw).split([';', '\n']).map(str::trim).filter(|t| !t.is_empty()).map(str::to_owned).collect()
    } else {
        strings(kw)
    };
    v["keywords"] = json!(terms);
    v
}
fn rights(v: &Value, a: &Value) -> String {
    let year = s(&v["date"]).get(..4).unwrap_or("");
    let holder = s(&a["copyright"]["holder"]);
    let statement = v["copyright"].as_str().or_else(|| a["copyright"]["statement"].as_str()).map_or_else(
        || if holder.is_empty() { String::new() } else { joined(&["©", year, holder], " ") },
        str::to_owned,
    );
    let mut inner = text("copyright-statement", &statement);
    if !statement.is_empty() || !holder.is_empty() {
        inner += &text("copyright-year", a["copyright"]["year"].as_str().unwrap_or(year));
    }
    inner += &text("copyright-holder", holder);
    let lic = &a["license"];
    let kind = v["license"].as_str().unwrap_or(s(&lic["type"]));
    let url = lic["url"].as_str().map_or_else(|| license_url(kind), str::to_string);
    let phrase = lic["statement"].as_str().unwrap_or(if kind.is_empty() { &url } else { kind });
    if !phrase.is_empty() || !url.is_empty() {
        let open = if kind.to_uppercase().starts_with("CC") { "open-access" } else { "" };
        inner += &tag("license", &[("license-type", open)], text("ali:license_ref", &url) + &text("license-p", phrase));
    }
    group("permissions", inner)
}
impl Writer<'_> {
    pub(super) fn book_meta(&mut self, fm: &Value, article: &Value) -> (Value, String) {
        let title = if self.settings.omit_implicit_title { "" } else { self.book.document.name() };
        let meta = imprint(fm, self.book.document.config(), &self.lang, title);
        let mut prefix = String::new();
        if let Some(c) = meta.get("collection") {
            prefix = node(
                "collection-meta",
                node("title-group", text("title", s(&c["title"]))) + &text("isbn", s(&c["isbn"])),
            );
        }
        let mut v = field("book-id", meta["doi"].as_str().unwrap_or(s(&article["doi"])), &[("book-id-type", "doi")]);
        v += &node(
            "book-title-group",
            node("book-title", escape(s(&meta["title"]))) + &text("subtitle", s(&meta["subtitle"])),
        );
        if !list(&article["authors"]).is_empty() {
            let mut a = article.clone();
            for p in a["authors"].as_array_mut().unwrap() {
                p["corresponding"] = false.into();
                p["equalContrib"] = false.into();
            }
            v += &contrib::authors(&a, &self.lang, false, super::super::Profile::General, &mut self.ids).0;
        } else {
            let mut people = String::new();
            for p in list(&meta["contributors"]) {
                let raw = &p["name"];
                let name = if s(raw).contains([' ', ','])
                    && let Some(n) = person(raw)
                {
                    person_xml(&n)
                } else {
                    text("string-name", s(raw))
                };
                people += &tag("contrib", &[("contrib-type", s(&p["type"]))], name);
            }
            v += &group("contrib-group", people);
        }
        v += &date("pub-date", s(&meta["date"]), &[("publication-format", "print"), ("date-type", "pub")]);
        for (i, item) in list(&meta["isbns"]).iter().enumerate() {
            let value = s(&item["value"]);
            if !isbn(value) {
                self.warn("isbnInvalid", format!("\"{value}\" is not a valid ISBN"), Some(&format!("isbn[{}]", i + 1)));
            }
            v += &field(
                "isbn",
                value,
                &[("publication-format", s(&item["format"])), ("content-type", s(&item["version"]))],
            );
        }
        if let Some(p) = meta["publisher"].as_str() {
            v += &node("publisher", text("publisher-name", p) + &text("publisher-loc", s(&meta["publisherLocation"])));
        }
        v += &text("edition", s(&meta["edition"]));
        v += &rights(&meta, article);
        v += &group("abstract", text("p", s(&meta["abstract"])));
        let keys = list(&meta["keywords"]).iter().map(|k| text("kwd", s(k))).collect::<String>();
        if !keys.is_empty() {
            v += &tag("kwd-group", &[("kwd-group-type", "author")], keys);
        }
        (meta, prefix + &node("book-meta", v))
    }
}
