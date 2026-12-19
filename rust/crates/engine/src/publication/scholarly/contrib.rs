use super::{
    Profile,
    metadata::{credit, list, s},
    xml::{Ids, escape, field, group, node, tag, text},
};
use serde_json::Value;
use std::{collections::BTreeMap, sync::OnceLock};

fn regions(lang: &str) -> (&'static [&'static str], &'static [&'static str], &'static [&'static str]) {
    type Catalog = BTreeMap<&'static str, Vec<&'static str>>;
    static ROWS: OnceLock<Catalog> = OnceLock::new();
    let data = ROWS.get_or_init(|| {
        include_str!("../../../data/regions.tsv")
            .lines()
            .filter_map(|line| {
                let (key, values) = line.split_once('\t')?;
                Some((key, values.split('\t').collect()))
            })
            .collect()
    });
    let lang = lang.to_ascii_lowercase().replace('_', "-");
    let base = lang.split('-').next().unwrap_or("");
    let own = data.get(lang.as_str()).or_else(|| data.get(base)).or_else(|| {
        if base == "zh" {
            data.get(if matches!(lang.as_str(), "zh-tw" | "zh-hk" | "zh-mo") { "zh-hant" } else { "zh-hans" })
        } else {
            None
        }
    });
    let en = &data["en"];
    (&data["iso"], en, own.unwrap_or(en))
}
/// Return (code, English or supplied name, local spelling).
fn country<'a>(value: &'a str, lang: &str) -> (String, &'a str, &'a str) {
    if value.is_empty() {
        return (String::new(), "", "");
    }
    let (codes, en, local) = regions(lang);
    if value.len() == 2 && value.bytes().all(|c| c.is_ascii_alphabetic()) {
        let code = value.to_ascii_uppercase();
        return match codes.binary_search(&code.as_str()) {
            Ok(i) => (code, en[i], local[i]),
            Err(_) => (code, value, value),
        };
    }
    let lower = value.to_lowercase();
    for row in [en, local] {
        if let Some(i) = row.iter().position(|v| v.to_lowercase() == lower) {
            return (codes[i].into(), value, value);
        }
    }
    (String::new(), value, value)
}
pub(super) fn joined(v: &[&str], sep: &str) -> String {
    v.iter().copied().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(sep)
}
fn affiliation(f: &Value, id: &str, label: &str, lang: &str, profile: Profile) -> String {
    let (code, name, local) = country(s(&f["country"]), lang);
    let place = field("country", name, &[("country", &code)]);
    let department = s(&f["department"]);
    let institute = s(&f["institution"]);
    let city = s(&f["city"]);
    let raw = s(&f["text"]);
    let mut inner = text("label", label);
    if profile == Profile::Scielo {
        let original =
            if raw.is_empty() { joined(&[department, institute, city, local], ", ") } else { raw.to_owned() };
        inner += &tag("institution", &[("content-type", "original")], escape(&original));
        inner += &field("institution", institute, &[("content-type", "orgname")]);
        inner += &field("institution", department, &[("content-type", "orgdiv1")]);
        inner += &group("addr-line", text("city", city));
        inner += &place;
    } else if institute.is_empty() && department.is_empty() && !raw.is_empty() {
        inner += &joined(&[&escape(raw), &place], ", ");
    } else {
        let wrap = field("institution-id", s(&f["ror"]), &[("institution-id-type", "ror")])
            + &field("institution", department, &[("content-type", "dept")])
            + &text("institution", institute);
        inner += &joined(&[&group("institution-wrap", wrap), &text("city", city), &place], ", ");
    }
    tag("aff", &[("id", id)], inner)
}
pub(super) fn person_xml(n: &Value) -> String {
    node(
        "name",
        text("surname", s(&n["family"])) + &text("given-names", s(&n["given"])) + &text("suffix", s(&n["suffix"])),
    )
}
fn ref_mark(ty: &str, id: &str, label: &str) -> String {
    tag("xref", &[("ref-type", ty), ("rid", id)], text("sup", label))
}
fn contributor(author: &Value) -> String {
    let mut inner = String::new();
    if let Some(orcid) = author["orcid"].as_str() {
        inner += &field(
            "contrib-id",
            &format!("https://orcid.org/{orcid}"),
            &[("contrib-id-type", "orcid"), ("authenticated", "false")],
        );
    }
    inner += &if let Some(collab) = author["collab"].as_str() {
        text("collab", collab)
    } else {
        person_xml(&author["name"])
    };
    for k in list(&author["roles"]).iter().filter_map(Value::as_str) {
        let name = credit(k);
        let url = format!("https://credit.niso.org/contributor-roles/{k}/");
        inner += &field(
            "role",
            name,
            &[
                ("vocab", "credit"),
                ("vocab-identifier", "https://credit.niso.org/"),
                ("vocab-term", name),
                ("vocab-term-identifier", &url),
            ],
        );
    }
    inner
}
fn correspondence(author: &Value, id: &str) -> String {
    let name = &author["name"];
    let who =
        author["collab"].as_str().map_or_else(|| joined(&[s(&name["given"]), s(&name["family"])], " "), str::to_owned);
    let mut inner = text("label", "*") + &escape(&format!("Correspondence: {who}"));
    if let Some(address) = author["email"].as_str() {
        inner += ", ";
        inner += &text("email", address);
    }
    tag("corresp", &[("id", id)], inner)
}
pub(super) fn authors(a: &Value, lang: &str, authoring: bool, profile: Profile, ids: &mut Ids) -> (String, String) {
    let people = list(&a["authors"]);
    if people.is_empty() {
        let group =
            if authoring { node("contrib-group", node("contrib", text("collab", "Anonymous"))) } else { String::new() };
        return (group, String::new());
    }
    let entries = list(&a["affiliations"]);
    let declared: BTreeMap<_, _> = entries.iter().map(|f| (s(&f["id"]), f)).collect();
    let mut order = Vec::new();
    let mut numbers = BTreeMap::new();
    let keys =
        people.iter().flat_map(|p| list(&p["affiliations"]).iter().map(s)).chain(entries.iter().map(|f| s(&f["id"])));
    for key in keys {
        if declared.contains_key(key) && !numbers.contains_key(key) {
            order.push(key);
            numbers.insert(key, order.len());
        }
    }
    let label = |key: &str| if numbers.len() > 1 { numbers[key].to_string() } else { String::new() };
    let equal = if !authoring && people.iter().any(|a| a["equalContrib"] == true) {
        ids.fresh("equal-contrib")
    } else {
        String::new()
    };
    let mut contributors = String::new();
    let mut notes = String::new();
    for (i, p) in people.iter().enumerate() {
        let corresponding = p["corresponding"] == true && !authoring;
        let equal_contrib = p["equalContrib"] == true && !authoring;
        let mut inner = contributor(p);
        let address = text("email", s(&p["email"]));
        if !authoring {
            inner += &address;
        }
        for key in list(&p["affiliations"]).iter().map(s) {
            if let Some(f) = declared.get(key) {
                inner += &if authoring {
                    affiliation(f, "", "", lang, profile)
                } else {
                    ref_mark("aff", &ids.assign("aff", key), &label(key))
                };
            }
        }
        if authoring {
            inner += &address;
        }
        if corresponding {
            let id = ids.assign("corresp", &i.to_string());
            inner += &ref_mark("corresp", &id, "*");
            notes += &correspondence(p, &id);
        }
        if equal_contrib {
            inner += &ref_mark("fn", &equal, "†");
        }
        contributors += &tag(
            "contrib",
            &[
                ("contrib-type", "author"),
                ("corresp", if corresponding { "yes" } else { "" }),
                ("equal-contrib", if equal_contrib { "yes" } else { "" }),
            ],
            inner,
        );
    }
    if !authoring {
        for key in order {
            contributors += &affiliation(declared[key], &ids.assign("aff", key), &label(key), lang, profile);
        }
    }
    if !equal.is_empty() {
        notes += &tag(
            "fn",
            &[("fn-type", "equal"), ("id", &equal)],
            text("label", "†") + &text("p", "These authors contributed equally to this work."),
        );
    }
    (tag("contrib-group", &[("content-type", "authors")], contributors), notes)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn regional_names_follow_the_pinned_catalog() {
        assert_eq!(country("es", "pt").1, "Spain");
        assert_eq!(country("Brasil", "pt-BR").0, "BR");
        assert_eq!(country("ES", "es-ES").2, "España");
        assert_eq!(country("Argentina", "ja").0, "AR");
        assert!(country("Unknown country", "de").0.is_empty());
    }
}
