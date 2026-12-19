use super::{latex_to_text, names::authors};
use serde_json::{Value, json};
use std::collections::BTreeMap;

fn category(kind: &str, url: bool) -> &'static str {
    match kind {
        "article" => "article-journal",
        "book" | "mvbook" | "proceedings" | "collection" | "manual" => "book",
        "booklet" => "pamphlet",
        "inbook" | "incollection" => "chapter",
        "inproceedings" | "conference" => "paper-conference",
        "phdthesis" | "mastersthesis" | "thesis" => "thesis",
        "techreport" | "report" => "report",
        "unpublished" => "manuscript",
        "misc" => "document",
        "online" | "electronic" | "www" => "webpage",
        "patent" => "patent",
        "dataset" => "dataset",
        "software" => "software",
        "standard" => "standard",
        "periodical" => "periodical",
        "legislation" => "legislation",
        "jurisdiction" => "legal_case",
        _ if url => "webpage",
        _ => "document",
    }
}
fn lang(s: &str) -> &str {
    match s {
        "english" => "en",
        "american" => "en-US",
        "british" => "en-GB",
        "spanish" => "es",
        "french" => "fr",
        "german" | "ngerman" => "de",
        "italian" => "it",
        "portuguese" => "pt",
        "brazilian" => "pt-BR",
        "catalan" => "ca",
        "dutch" => "nl",
        "greek" => "el",
        "polutonikogreek" => "grc",
        "ukrainian" => "uk",
        "belarusian" => "be",
        "bulgarian" => "bg",
        "serbianc" | "serbian" => "sr",
        "macedonian" => "mk",
        "kazakh" => "kk",
        "mongolian" => "mn",
        "chinese" | "simplified chinese" => "zh-CN",
        "traditional chinese" => "zh-TW",
        "japanese" => "ja",
        "korean" => "ko",
        "russian" => "ru",
        _ => s,
    }
}
fn pages(s: &str) -> String {
    let mut out = String::new();
    let mut dash = false;
    for c in s.chars() {
        if c == '-' || c == '–' {
            if !dash {
                out.truncate(out.trim_end().len());
                out.push('–');
            }
            dash = true;
        } else if !(dash && c.is_whitespace()) {
            out.push(c);
            dash = false;
        }
    }
    out
}
fn doi(s: &str) -> &str {
    for p in ["http://dx.doi.org/", "https://dx.doi.org/", "https://doi.org/", "http://doi.org/"] {
        if s.get(..p.len()).is_some_and(|k| k.eq_ignore_ascii_case(p)) {
            return &s[p.len()..];
        }
    }
    s
}
pub(super) fn iso(mut s: &str, strict: bool) -> Option<Vec<i32>> {
    let minus = strict && s.starts_with('-');
    if minus {
        s = &s[1..];
    }
    let mut d = Vec::<i32>::new();
    for max in [4, 2, 2] {
        let n = s.bytes().take(max).take_while(u8::is_ascii_digit).count();
        if n == 0 {
            if strict {
                return None;
            }
            break;
        }
        d.push(s[..n].parse().ok()?);
        s = &s[n..];
        if s.is_empty() || d.len() == 3 || !s.starts_with('-') {
            break;
        }
        s = &s[1..];
    }
    if d.is_empty() || (strict && !s.is_empty()) {
        return None;
    }
    if minus {
        d[0] = -d[0];
    }
    Some(d)
}
fn month(s: &str) -> Option<usize> {
    let short = s.get(..3).unwrap_or(s);
    "jan feb mar apr may jun jul aug sep oct nov dec"
        .split(' ')
        .position(|m| m.eq_ignore_ascii_case(short))
        .map(|i| i + 1)
        .or_else(|| if s.len() <= 2 { s.parse().ok() } else { None })
        .filter(|&m| m != 0)
}
pub(super) fn make(kind: &str, key: &str, mut fields: BTreeMap<String, String>) -> Value {
    let category = category(kind, fields.get("url").is_some_and(|s| !s.is_empty()));
    let mut item = json!({"id":key,"type":category});
    for k in ["author", "editor", "translator"] {
        if let Some(raw) = fields.remove(k)
            && !raw.is_empty()
        {
            item[k] = authors(&raw);
        }
    }
    for (k, v) in &mut fields {
        *v = if matches!(k.as_str(), "url" | "doi" | "eprint" | "file") {
            v.trim().to_owned()
        } else {
            latex_to_text(v)
        };
    }
    let field = |key: &str| fields.get(key).map_or("", String::as_str);
    let issue = if category == "article-journal" { "issue" } else { "number" };
    for (out, keys) in [
        ("title", "title"),
        ("title-short", "shorttitle"),
        ("container-title", "journaltitle journal booktitle"),
        ("container-title-short", "shortjournal"),
        ("collection-title", "series"),
        ("publisher", "publisher school institution organization"),
        ("publisher-place", "location address"),
        ("volume", "volume"),
        (issue, if issue == "issue" { "number issue" } else { "number" }),
        ("page", "pages"),
        ("edition", "edition"),
        ("chapter-number", "chapter"),
        ("genre", "type"),
        ("ISBN", "isbn"),
        ("ISSN", "issn"),
        ("DOI", "doi"),
        ("URL", "url"),
        ("note", "note"),
        ("language", "langid language"),
    ] {
        let Some(s) = keys.split(' ').find_map(|k| fields.get(k)) else {
            continue;
        };
        let value = match out {
            "page" => pages(s),
            "DOI" => doi(s).to_owned(),
            "language" => lang(&s.to_lowercase()).to_owned(),
            _ => s.clone(),
        };
        if !value.is_empty() {
            item[out] = value.into();
        }
    }
    if !fields.contains_key("type") && matches!(kind, "phdthesis" | "mastersthesis") {
        item["genre"] = if kind == "phdthesis" { "PhD thesis" } else { "Master's thesis" }.into();
    }
    let date = field("date");
    let year = field("year");
    if !date.is_empty() {
        item["issued"] =
            iso(date, false).map_or_else(|| json!({"literal":latex_to_text(date)}), |d| json!({"date-parts":[d]}));
    } else if !year.is_empty() {
        if year.len() <= 4
            && year.bytes().all(|b| b.is_ascii_digit())
            && let Ok(y) = year.parse::<usize>()
        {
            let mut d = vec![y];
            d.extend(month(field("month")));
            item["issued"] = json!({"date-parts":[d]});
        } else {
            item["issued"] = json!({"literal":latex_to_text(year)});
        }
    }
    let url = field("urldate");
    if url.as_bytes().get(4) == Some(&b'-')
        && let Some(d) = iso(url, false)
        && d.len() == 3
    {
        item["accessed"] = json!({"date-parts":[d]});
    }
    item
}
