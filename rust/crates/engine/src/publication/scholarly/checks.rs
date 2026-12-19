//! Structural checks on independently supplied XML. No external entity
//! expansion, schema downloads, DOM, disk or DTD processing.
use super::{Finding, Profile};
use crate::{Error, Result};
use roxmltree::{Document, Node, ParsingOptions};
use std::collections::{BTreeMap, BTreeSet};

type Element<'a> = Node<'a, 'a>;

fn children<'a>(node: Element<'a>, name: &'static str) -> Option<Element<'a>> {
    node.children().find(|c| c.has_tag_name(name))
}
fn all<'a>(node: Element<'a>, name: &'static str) -> impl Iterator<Item = Element<'a>> {
    node.descendants().filter(move |c| c.has_tag_name(name))
}
fn has(node: Element<'_>, name: &'static str) -> bool {
    children(node, name).is_some()
}
fn content(node: Element<'_>) -> String {
    node.descendants().filter(Node::is_text).filter_map(|n| n.text()).collect()
}
fn href<'a>(node: Element<'a>) -> Option<&'a str> {
    node.attribute(("http://www.w3.org/1999/xlink", "href"))
}
/// The parser forbids DTDs. Allow a conventional external identifier in
/// the prologue by omitting the prologue from the XML presented to it.
/// Never accept an internal subset or resolve anything from the identifier.
fn root_xml(xml: &str) -> Result<&str> {
    if xml.len() > 128 * 1024 * 1024 {
        return Err(Error::Limit("scholarly XML size"));
    }
    let mut input = xml.trim_start_matches('\u{feff}').trim_start();
    loop {
        let end = if input.starts_with("<?") {
            "?>"
        } else if input.starts_with("<!--") {
            "-->"
        } else {
            break;
        };
        input = input.split_once(end).ok_or_else(|| Error::Export("incomplete XML prologue".into()))?.1.trim_start()
    }
    if let Some(tail) = input.strip_prefix("<!DOCTYPE ") {
        let Some((decl, body)) = tail.split_once('>') else { return Err(Error::Export("incomplete DOCTYPE".into())) };
        if decl.contains(['<', '[', ']'])
            || decl.len() > 4096
            || decl.split_whitespace().next().is_none_or(|s| !matches!(s, "article" | "book"))
        {
            return Err(Error::Unsupported("scholarly DTD declaration".into()));
        }
        Ok(body.trim_start())
    } else {
        Ok(xml)
    }
}

struct Checks {
    out: Vec<Finding>,
    // Sibling numbers are computed once to avoid rescanning long lists
    // of references for each warning path.
    indexes: Vec<u32>,
}
impl Checks {
    fn new(root: Element<'_>) -> Result<Self> {
        let mut indexes = vec![];
        for n in root.descendants().filter(Node::is_element) {
            if n.ancestors().nth(257).is_some() {
                return Err(Error::Limit("scholarly element nesting"));
            }
            let mut counters = BTreeMap::new();
            for c in n.children().filter(Node::is_element) {
                let index = c.id().get() as usize;
                if indexes.len() <= index {
                    indexes.resize(index + 1, 0)
                }
                let (first, count) = counters.entry(c.tag_name().name()).or_insert((index, 0));
                *count += 1;
                if *count > 1 {
                    indexes[*first] = 1;
                    indexes[index] = *count;
                }
            }
        }
        Ok(Self { out: vec![], indexes })
    }
    fn path(&self, n: Element<'_>) -> String {
        let mut parts: Vec<String> = n
            .ancestors()
            .filter(Node::is_element)
            .map(|p| {
                let index = self.indexes.get(p.id().get() as usize).copied().unwrap_or(0);
                let name = p.tag_name().name();
                if index > 0 { format!("{name}[{index}]") } else { name.to_owned() }
            })
            .collect();
        parts.reverse();
        parts.join("/")
    }
    fn warn(&mut self, code: &'static str, message: impl Into<String>, item: Option<Element<'_>>) {
        if self.out.len() >= 16_384 {
            return;
        }
        self.out.push(Finding { code, message: message.into(), path: item.map(|n| self.path(n)) });
    }
    fn general(&mut self, root: Element<'_>) {
        let mut ids = BTreeSet::new();
        for n in root.descendants().filter(Node::is_element) {
            if let Some(id) = n.attribute("id")
                && !ids.insert(id)
            {
                self.warn("xmlInvalid", format!("The id \"{id}\" is given twice"), Some(n))
            }
        }
        for x in all(root, "xref") {
            for id in x.attribute("rid").unwrap_or("").split_whitespace() {
                if !ids.contains(id) {
                    self.warn(
                        "xmlInvalid",
                        format!("A cross-reference points to \"{id}\", which no element bears"),
                        Some(x),
                    )
                }
            }
        }
        for g in all(root, "graphic") {
            let fig = g.parent_element().filter(|n| n.has_tag_name("fig"));
            if !has(g, "alt-text") && !fig.is_some_and(|f| has(f, "alt-text")) {
                self.warn(
                    "missingAltText",
                    format!("A graphic ({}) has no alt-text", href(g).unwrap_or("no file")),
                    fig.or(Some(g)),
                );
            }
        }
        let mut tex = all(root, "inline-formula")
            .chain(all(root, "disp-formula"))
            .filter(|f| all(*f, "tex-math").next().is_some() && all(*f, "math").next().is_none());
        if let Some(first) = tex.next() {
            let count = 1 + tex.count();
            let plural = if count == 1 { " is" } else { "s are" };
            self.warn(
                "mathTexOnly",
                format!("{count} formula{plural} written as TeX only, without MathML"),
                Some(first),
            );
        }
        for x in all(root, "ref") {
            if !has(x, "element-citation") && !has(x, "nlm-citation") {
                self.warn(
                    "referenceUnstructured",
                    format!("The reference \"{}\" has no element-citation", x.attribute("id").unwrap_or("")),
                    Some(x),
                );
            }
        }
        if root.has_tag_name("book") {
            for p in all(root, "nav-pointer") {
                if let Some(id) = p.attribute("rid").filter(|s| !s.is_empty())
                    && !ids.contains(id)
                {
                    self.warn(
                        "xmlInvalid",
                        format!("A pointer of the contents or the index points to \"{id}\", which no element bears"),
                        Some(p),
                    )
                }
            }
            let titles = all(root, "book-title-group").next();
            if titles.and_then(|t| children(t, "book-title")).is_none_or(|n| content(n).trim().is_empty()) {
                self.warn("missingTitle", "The book has no title (book-meta/book-title-group/book-title)", titles);
                if titles.is_none()
                    && let Some(f) = self.out.last_mut()
                {
                    f.path = Some("book-meta".to_owned())
                }
            }
        }
    }
    fn pmc(&mut self, root: Element<'_>) {
        let meta = all(root, "article-meta").next();
        let k = "pmcRule";
        if root.attribute("article-type").is_none_or(str::is_empty) {
            self.warn(k, "The article has no @article-type", Some(root));
        }
        if meta.is_none_or(|m| all(m, "pub-date").next().is_none()) {
            self.warn(k, "article-meta needs at least one pub-date", meta);
        }
        if meta.is_none_or(|m| all(m, "license").next().is_none()) {
            self.warn(k, "article-meta/permissions needs a license", meta);
        }
        if meta.is_none_or(|m| !all(m, "article-id").any(|n| n.attribute("pub-id-type") == Some("doi"))) {
            self.warn(k, "The article has no DOI (article-id pub-id-type=\"doi\")", meta);
        }
        for g in all(root, "graphic") {
            let path = href(g).unwrap_or("");
            if !path.rsplit_once('.').is_some_and(|(_, ext)| {
                matches!(ext.to_ascii_lowercase().as_str(), "tif" | "tiff" | "jpeg" | "jpg" | "png" | "eps" | "gif")
            }) {
                self.warn(k, format!("The graphic \"{path}\" is not a TIFF, JPEG, PNG or EPS file"), Some(g));
            }
        }
        if let Some(m) = meta {
            for a in all(m, "aff") {
                if !has(a, "country") {
                    let id =
                        a.attribute("id").map(str::to_owned).unwrap_or_else(|| content(a).chars().take(40).collect());
                    self.warn(k, format!("The affiliation \"{id}\" has no country"), Some(a))
                }
            }
            for c in all(m, "contrib") {
                if !has(c, "collab")
                    && !children(c, "name").is_some_and(|name| has(name, "given-names") && has(name, "surname"))
                {
                    self.warn(k, "A contributor needs a surname and given names, or a collab", Some(c))
                }
            }
        }
        let journal = all(root, "journal-meta").next();
        if journal.is_none_or(|m| all(m, "issn").next().is_none()) {
            self.warn(k, "journal-meta needs an issn", journal.or(Some(root)))
        }
    }
    fn scielo(&mut self, root: Element<'_>) {
        let k = "scieloRule";
        for a in all(root, "aff") {
            let has_type = |kind: &str| all(a, "institution").any(|i| i.attribute("content-type") == Some(kind));
            if !has_type("original") {
                self.warn(
                    k,
                    "An affiliation needs institution content-type=\"original\" (the affiliation as printed)",
                    Some(a),
                )
            }
            if !has_type("orgname") {
                self.warn(k, "An affiliation needs institution content-type=\"orgname\"", Some(a))
            }
            if children(a, "country").and_then(|c| c.attribute("country")).is_none_or(str::is_empty) {
                self.warn(k, "An affiliation needs a country with its ISO code (country/@country)", Some(a))
            }
        }
        for r in all(root, "ref") {
            if !has(r, "mixed-citation") || !has(r, "element-citation") {
                self.warn(
                    k,
                    format!(
                        "The reference \"{}\" needs both mixed-citation and element-citation",
                        r.attribute("id").unwrap_or("")
                    ),
                    Some(r),
                )
            }
        }
    }
}

/// Check independently supplied JATS or BITS XML for missing identifiers,
/// alt text, math, structured citations, navigation and profile-specific
/// metadata. Run a separate offline validator for full DTD validation.
pub fn check(xml: &str, profile: Profile) -> Result<Vec<Finding>> {
    let doc = Document::parse_with_options(
        root_xml(xml)?,
        ParsingOptions { allow_dtd: false, nodes_limit: 1_000_000, ..Default::default() },
    )
    .map_err(|e| Error::Export(format!("The XML is not well formed: {e}")))?;
    let root = doc.root_element();
    if !matches!(root.tag_name().name(), "book" | "article") {
        return Err(Error::Export("expected a JATS article or BITS book".into()));
    }
    let mut checks = Checks::new(root)?;
    checks.general(root);
    match profile {
        Profile::Pmc => checks.pmc(root),
        Profile::Scielo => checks.scielo(root),
        Profile::General => (),
    }
    if checks.out.len() >= 16384 {
        return Err(Error::Limit("scholarly diagnostics"));
    }
    Ok(checks.out)
}
