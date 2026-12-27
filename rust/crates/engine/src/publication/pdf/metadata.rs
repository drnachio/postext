//! Use the same normalized scholarly metadata as XML publication. Historic
//! PDF/A parts require a schema description for each extension property.
use super::{
    file::{File, Ref, string},
    settings::Target,
};
use crate::{
    Metadata, Result,
    publication::{book::Book, scholarly::article_metadata, xml::Xml},
};
use serde_json::Value;
use std::fmt::Write;
use uuid::Uuid;

pub(super) fn stamp(utc: &str) -> String {
    format!("D:{}Z", utc.chars().filter(char::is_ascii_digit).collect::<String>())
}
pub(super) fn language(tag: &str) -> String {
    // All PDF /Lang entries and dc:language share this boundary. In
    // particular, a local tag may come straight from a source attribute.
    let mut result = String::with_capacity(tag.len());
    let mut suffix = false;
    for (i, part) in tag.trim().split(['-', '_']).enumerate() {
        if i > 0 {
            result.push('-');
        }
        let start = result.len();
        result.push_str(part);
        let token = &mut result[start..];
        token.make_ascii_lowercase();
        if part.len() == 1 {
            suffix = true;
        } else if i > 0 && !suffix && token.bytes().all(|c| c.is_ascii_alphabetic()) {
            match token.len() {
                2 => token.make_ascii_uppercase(),
                4 => token[..1].make_ascii_uppercase(),
                _ => {}
            }
        }
    }
    result
}
/// Whether a tag has the form that a reader accepts in /Lang. One written in
/// the text can be anything.
pub(super) fn is_language(tag: &str) -> bool {
    tag.trim().split(['-', '_']).enumerate().all(|(i, part)| {
        let known = |b: &u8| b.is_ascii_alphabetic() || i > 0 && b.is_ascii_digit();
        (1..=8).contains(&part.len()) && part.as_bytes().iter().all(known)
    })
}

/// Compare source and publication spellings without allocating per block.
pub(super) fn same_language(a: &str, b: &str) -> bool {
    fn bytes(s: &str) -> impl Iterator<Item = u8> + '_ {
        s.trim().bytes().map(|b| if b == b'_' { b'-' } else { b.to_ascii_lowercase() })
    }
    a == b || bytes(a).eq(bytes(b))
}
fn text(v: &Value) -> &str {
    v.as_str().unwrap_or("").trim()
}
fn article(book: &Book<'_>, m: &mut Metadata) -> Value {
    let Some(front) = book.view.chapter(0).map(|p| &p.front.metadata) else { return Value::Null };
    if front["article"].is_null() {
        return Value::Null;
    }
    let a = article_metadata(front).0;
    if let Some(authors) = a["authors"].as_array() {
        let names = authors
            .iter()
            .map(|p| {
                if let Some(s) = p["collab"].as_str() {
                    return s.to_owned();
                }
                let n = &p["name"];
                if let Some(s) = n["literal"].as_str() {
                    return s.to_owned();
                }
                ["given", "family", "suffix"]
                    .iter()
                    .map(|k| text(&n[*k]))
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>();
        if !names.is_empty() {
            m.creators = names
        }
    }
    if m.rights.is_empty() {
        m.rights = text(&a["license"]["type"]).to_owned()
    }
    a
}
const UA: &str = "http://www.aiim.org/pdfua/ns/id/";
const X: &str = "http://www.npes.org/pdfx/ns/id/";
const PRISM: &str = "http://prismstandard.org/namespaces/basic/2.0/";
const TDM: &str = "http://www.w3.org/ns/tdmrep/";
const PDF: &str = "http://ns.adobe.com/pdf/1.3/";
fn extension(out: &mut String, prefix: &str, uri: &str, label: &str, properties: &[(&str, &str)]) -> Result<()> {
    if properties.is_empty() {
        return Ok(());
    }
    write!(
        out,
        r#"<rdf:li rdf:parseType="Resource"><pdfaSchema:schema>{label}</pdfaSchema:schema><pdfaSchema:namespaceURI>{uri}</pdfaSchema:namespaceURI><pdfaSchema:prefix>{prefix}</pdfaSchema:prefix><pdfaSchema:property><rdf:Seq>"#
    )?;
    let category = if prefix == "tdm" { "external" } else { "internal" };
    for (field, kind) in properties {
        write!(
            out,
            r#"<rdf:li rdf:parseType="Resource"><pdfaProperty:name>{field}</pdfaProperty:name><pdfaProperty:valueType>{kind}</pdfaProperty:valueType><pdfaProperty:category>{category}</pdfaProperty:category><pdfaProperty:description>{label} {field}</pdfaProperty:description></rdf:li>"#
        )?;
    }
    out.push_str("</rdf:Seq></pdfaSchema:property></rdf:li>");
    Ok(())
}
fn extra(s: &mut String, schemas: &mut String, article: &Value, tdm: &Value) -> Result<()> {
    let a = article;
    let j = &a["journal"];
    let doi = text(&a["doi"]);
    let url = if doi.is_empty() { String::new() } else { format!("https://doi.org/{doi}") };
    let mut fields = vec![];
    for (k, v) in [
        ("aggregationType", if j.is_object() { "journal" } else { "" }),
        ("publicationName", text(&j["title"])),
        ("issn", text(&j["issn"]["print"])),
        ("eIssn", text(&j["issn"]["electronic"])),
        ("volume", text(&a["volume"])),
        ("number", text(&a["issue"])),
        ("startingPage", text(&a["fpage"])),
        ("endingPage", text(&a["lpage"])),
        ("pageRange", if a["fpage"].is_null() { text(&a["elocation"]) } else { "" }),
        ("doi", doi),
        ("url", &url),
    ] {
        if v.is_empty() {
            continue;
        }
        writeln!(s, "<prism:{k}>{}</prism:{k}>", Xml(v))?;
        fields.push((k, if k == "url" { "URL" } else { "Text" }));
    }
    extension(schemas, "prism", PRISM, "PRISM Basic Metadata", &fields)?;
    let license = text(&a["license"]["url"]);
    if !license.is_empty() {
        writeln!(s, "<xmpRights:WebStatement>{}</xmpRights:WebStatement>", Xml(license))?
    }
    let v = if tdm.is_object() { &tdm["reservation"] } else { tdm };
    let yes = v == true || v == 1 || text(v) == "1";
    if yes || v == false || v == 0 || text(v) == "0" {
        writeln!(s, "<tdm:reservation>{}</tdm:reservation>", u8::from(yes))?;
        let p = text(&tdm["policy"]);
        if yes && (p.starts_with("https://") || p.starts_with("http://")) && super::super::book::external(p) {
            writeln!(s, "<tdm:policy>{}</tdm:policy>", Xml(p))?;
        }
        extension(schemas, "tdm", TDM, "W3C TDMRep", &[("reservation", "Integer"), ("policy", "URL")])?;
    }
    Ok(())
}
fn alternate(out: &mut String, field: &str, value: &str) -> Result<()> {
    if !value.is_empty() {
        writeln!(
            out,
            r#"<dc:{field}><rdf:Alt><rdf:li xml:lang="x-default">{}</rdf:li></rdf:Alt></dc:{field}>"#,
            Xml(value)
        )?
    }
    Ok(())
}
fn list(out: &mut String, field: &str, kind: &str, values: &[String]) -> Result<()> {
    if values.is_empty() {
        return Ok(());
    }
    write!(out, "<dc:{field}><rdf:{kind}>")?;
    for v in values {
        write!(out, "<rdf:li>{}</rdf:li>", Xml(v))?
    }
    writeln!(out, "</rdf:{kind}></dc:{field}>")?;
    Ok(())
}
pub(super) fn write(
    file: &mut File,
    book: &Book<'_>,
    t: Target,
    overrides: &Metadata,
) -> Result<(String, Option<Ref>)> {
    let mut m = book.meta.clone();
    let article = article(book, &mut m);
    if !overrides.creators.is_empty() {
        m.creators.clone_from(&overrides.creators)
    }
    if m.description.is_empty() {
        m.description.clone_from(&m.subtitle)
    }
    if m.subjects.len() == 1 && overrides.subjects.is_empty() {
        m.subjects =
            m.subjects[0].split([',', ';']).map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned).collect();
    }
    let dates = stamp(&m.modified);
    let authors = m.creators.join(", ");
    let keywords = m.subjects.join(", ");
    let ua = if t.ua == 0 && t.part < 4 && t.tagged { 1 } else { t.ua };
    let info = if !t.two() {
        let mut fields = format!(
            "<< /Title {} /Creator (postext) /Producer (postext-rust) /CreationDate ({dates}) /ModDate ({dates})",
            string(&m.title)
        );
        for (k, v) in [("Author", &authors), ("Subject", &m.description), ("Keywords", &keywords)] {
            if !v.is_empty() {
                write!(fields, " /{k} {}", string(v))?
            }
        }
        if let Some(x) = t.press {
            write!(fields, " /GTS_PDFXVersion {} /Trapped /False", string(x))?
        }
        fields.push_str(" >>");
        Some(file.add(&fields)?)
    } else {
        None
    };
    if t.part == 0 && t.press.is_none() && !t.tagged {
        return Ok((String::new(), info));
    }
    let mut x = format!(
        r#"<?xpacket begin="{}" id="W5M0MpCehiHzreSzNTczkc9d"?>
<x:xmpmeta xmlns:x="adobe:ns:meta/">
<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
<rdf:Description rdf:about="" xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:pdf="{PDF}" xmlns:xmp="http://ns.adobe.com/xap/1.0/" xmlns:xmpMM="http://ns.adobe.com/xap/1.0/mm/" xmlns:pdfaid="http://www.aiim.org/pdfa/ns/id/" xmlns:pdfuaid="{UA}" xmlns:pdfxid="{X}" xmlns:prism="{PRISM}" xmlns:tdm="{TDM}" xmlns:xmpRights="http://ns.adobe.com/xap/1.0/rights/">
"#,
        '\u{feff}'
    );
    alternate(&mut x, "title", &m.title)?;
    if !authors.is_empty() {
        list(&mut x, "creator", "Seq", &[authors])?
    }
    list(&mut x, "language", "Bag", &[language(&m.language)])?;
    x.push_str("<xmp:CreatorTool>postext</xmp:CreatorTool>\n");
    let mut schemas = String::new();
    if t.part != 0 || t.press.is_some() {
        if t.part != 0 {
            alternate(&mut x, "description", &m.description)?;
            list(&mut x, "subject", "Bag", &m.subjects)?;
            if !m.publisher.is_empty() {
                list(&mut x, "publisher", "Bag", std::slice::from_ref(&m.publisher))?
            }
            alternate(&mut x, "rights", &m.rights)?;
            if !m.identifier.is_empty() {
                writeln!(x, "<dc:identifier>{}</dc:identifier>", Xml(&m.identifier))?
            }
        }
        x.push_str("<dc:format>application/pdf</dc:format>\n<pdf:Producer>postext-rust</pdf:Producer>\n");
        if t.part != 0 && !keywords.is_empty() {
            writeln!(x, "<pdf:Keywords>{}</pdf:Keywords>", Xml(&keywords))?
        }
        for k in ["CreateDate", "ModifyDate", "MetadataDate"] {
            writeln!(x, "<xmp:{k}>{}</xmp:{k}>", m.modified)?
        }
        let doc = Uuid::new_v5(&Uuid::NAMESPACE_URL, m.identifier.as_bytes());
        let instance = Uuid::new_v5(
            &doc,
            format!("{}-{}-{}", m.modified, book.view.revision(), book.view.page_count()).as_bytes(),
        );
        writeln!(
            x,
            "<xmpMM:DocumentID>uuid:{doc}</xmpMM:DocumentID><xmpMM:InstanceID>uuid:{instance}</xmpMM:InstanceID>"
        )?;
        let tdm = book.view.chapter(0).map(|p| &p.front.metadata["tdm"]).unwrap_or(&Value::Null);
        extra(&mut x, &mut schemas, &article, tdm)?;
    }
    if t.part != 0 {
        writeln!(x, "<pdfaid:part>{}</pdfaid:part>", t.part)?;
        if t.part == 4 {
            x.push_str("<pdfaid:rev>2020</pdfaid:rev>\n")
        }
        if let Some(level) = t.level {
            writeln!(x, "<pdfaid:conformance>{level}</pdfaid:conformance>")?
        }
    }
    if ua != 0 {
        writeln!(x, "<pdfuaid:part>{ua}</pdfuaid:part>")?;
        if ua == 2 {
            x.push_str("<pdfuaid:rev>2024</pdfuaid:rev>\n")
        }
        extension(&mut schemas, "pdfuaid", UA, "PDF/UA identification schema", &[("part", "Integer")])?;
    }
    if let Some(press) = t.press {
        writeln!(
            x,
            "<pdf:Trapped>False</pdf:Trapped><pdfxid:GTS_PDFXVersion>{press}</pdfxid:GTS_PDFXVersion><xmpMM:VersionID>1</xmpMM:VersionID><xmpMM:RenditionClass>default</xmpMM:RenditionClass>"
        )?;
        extension(&mut schemas, "pdfxid", X, "PDF/X ID Schema", &[("GTS_PDFXVersion", "Text")])?;
        extension(&mut schemas, "pdf", PDF, "Adobe PDF Schema", &[("Trapped", "Text")])?;
    }
    x.push_str("</rdf:Description>\n");
    if (1..=3).contains(&t.part) && !schemas.is_empty() {
        writeln!(
            x,
            r#"<rdf:Description rdf:about="" xmlns:pdfaExtension="http://www.aiim.org/pdfa/ns/extension/" xmlns:pdfaSchema="http://www.aiim.org/pdfa/ns/schema#" xmlns:pdfaProperty="http://www.aiim.org/pdfa/ns/property#"><pdfaExtension:schemas><rdf:Bag>{schemas}</rdf:Bag></pdfaExtension:schemas></rdf:Description>"#
        )?;
    }
    x.push_str("</rdf:RDF>\n</x:xmpmeta>\n<?xpacket end=\"w\"?>");
    let id = file.stream("/Type /Metadata /Subtype /XML", x.as_bytes(), false)?;
    Ok((format!(" /Metadata {id}"), info))
}
