//! ZIP directory and XML parsing. Only known styles and locales are cached.
//! A caller-supplied style remains owned by the caller's processor.
use super::mark;
use crate::{Error, Result};
use postext_compress::{ZipMember, zip_index};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{Arc, OnceLock},
};

const ARCHIVE: &[u8] = include_bytes!("../../../data/csl.bin");
/// License supplied with the pinned Chinese collation data.
pub const CLDR_LICENSE: &str = include_str!("../../../data/CLDR_LICENSE.txt");
/// Attribution and licenses for the original bundled styles and locales.
pub fn notices() -> Result<String> {
    let file = zip_index(ARCHIVE, 8 * 1024 * 1024)
        .map_err(|_| invalid("catalog"))?
        .into_iter()
        .find(|f| f.name() == b"THIRD_PARTY_LICENSES.md")
        .ok_or_else(|| invalid("notices"))?;
    Member { file, style: OnceLock::new(), locale: OnceLock::new() }.source()
}
struct Member {
    file: ZipMember,
    style: OnceLock<Result<Arc<Style>>>,
    locale: OnceLock<Result<Arc<Locale>>>,
}
impl Member {
    fn source(&self) -> Result<String> {
        let bytes = self.file.read(ARCHIVE).map_err(|_| invalid("catalog member"))?;
        String::from_utf8(bytes).map_err(|_| invalid("catalog UTF-8"))
    }
}
struct Catalog {
    styles: BTreeMap<String, Member>,
    locales: BTreeMap<String, Member>,
}
fn catalog() -> &'static Catalog {
    static DATA: OnceLock<Catalog> = OnceLock::new();
    DATA.get_or_init(|| {
        let mut out = Catalog { styles: BTreeMap::new(), locales: BTreeMap::new() };
        for file in zip_index(ARCHIVE, 8 * 1024 * 1024).expect("checked-in CSL catalog") {
            let name = std::str::from_utf8(file.name()).expect("CSL filename");
            let (store, id) = if let Some(id) = name.strip_prefix("styles/").and_then(|s| s.strip_suffix(".csl")) {
                (&mut out.styles, id)
            } else if let Some(id) = name.strip_prefix("locales/locales-").and_then(|s| s.strip_suffix(".xml")) {
                (&mut out.locales, id)
            } else {
                continue;
            };
            store.insert(id.to_owned(), Member { file, style: OnceLock::new(), locale: OnceLock::new() });
        }
        out
    })
}
/// The exact style identifiers included in this build, sorted by identifier.
pub fn styles() -> impl ExactSizeIterator<Item = &'static str> {
    catalog().styles.keys().map(String::as_str)
}
/// The bundled CSL locale tags in deterministic fallback order.
pub fn locales() -> impl ExactSizeIterator<Item = &'static str> {
    catalog().locales.keys().map(String::as_str)
}
/// Select a supported locale, including script-sensitive Chinese and Serbian.
pub fn pick_locale(wanted: &str) -> &'static str {
    if wanted.is_empty() {
        return "en-US";
    }
    let tag = wanted.replace('_', "-");
    if let Some(hit) = locales().find(|k| *k == tag) {
        return hit;
    }
    let lower = tag.to_lowercase();
    if lower.starts_with("zh") {
        return if ["hant", "tw", "hk", "mo"].iter().any(|k| lower.contains(k)) { "zh-TW" } else { "zh-CN" };
    }
    if lower == "pt-br" {
        return "pt-BR";
    }
    if lower.starts_with("sr-latn") {
        return "sr-Latn-RS";
    }
    let lang = language(&lower);
    locales().find(|k| language(k) == lang).unwrap_or("en-US")
}
pub(super) fn language(tag: &str) -> &str {
    tag.split(['-', '_']).next().unwrap_or("")
}
pub(super) fn invalid(s: &str) -> Error {
    Error::Configuration(format!("invalid CSL {s}"))
}

#[derive(Default, Debug)]
pub(super) struct Node {
    pub tag: String,
    pub attrs: Vec<(String, String)>,
    pub text: String,
    pub kids: Vec<Node>,
    /// Nothing changes the letters of what it prints or goes around it.
    pub bare: bool,
    /// What a condition asks, value by value.
    pub tests: Vec<(Test, String)>,
}
#[derive(Clone, Copy, Debug)]
pub(super) enum Test {
    Variable,
    Type,
    Locator,
    Numeric,
    Uncertain,
    Disambiguate,
    Position,
}
impl Test {
    fn of(attribute: &str) -> Option<Self> {
        Some(match attribute {
            "variable" => Self::Variable,
            "type" => Self::Type,
            "locator" => Self::Locator,
            "is-numeric" => Self::Numeric,
            "is-uncertain-date" => Self::Uncertain,
            "disambiguate" => Self::Disambiguate,
            "position" => Self::Position,
            _ => return None,
        })
    }
}
/// The attributes that do.
const DRESS: [&str; 10] = [
    "text-case",
    "strip-periods",
    "font-style",
    "font-weight",
    "font-variant",
    "text-decoration",
    "vertical-align",
    "quotes",
    "prefix",
    "suffix",
];
impl Node {
    pub fn attr(&self, name: &str) -> Option<&str> {
        self.attrs.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str())
    }
    pub fn get(&self, name: &str) -> &str {
        self.attr(name).unwrap_or("")
    }
    pub fn has(&self, k: &str) -> bool {
        self.attr(k).is_some()
    }
    pub fn is(&self, k: &str) -> bool {
        self.get(k) == "true"
    }
    pub fn child(&self, kind: &str) -> Option<&Self> {
        self.kids.iter().find(|n| n.tag == kind)
    }
    pub fn elements<'a>(&'a self, kind: &'a str) -> impl Iterator<Item = &'a Self> {
        self.kids.iter().filter(move |n| n.tag == kind)
    }
    /// Whether an element, or one inside it, passes a test.
    fn any(&self, test: &impl Fn(&Self) -> bool) -> bool {
        test(self) || self.kids.iter().any(|n| n.any(test))
    }
    /// Whether an element inside, or in a macro that it calls, has an attribute.
    fn mentions(&self, key: &str, macros: &BTreeMap<String, Node>) -> bool {
        let mut seen = std::collections::BTreeSet::new();
        let mut left = vec![self];
        while let Some(n) = left.pop() {
            if n.has(key) {
                return true;
            }
            left.extend(&n.kids);
            left.extend(n.attr("macro").filter(|id| seen.insert(*id)).and_then(|id| macros.get(id)));
        }
        false
    }
    fn copy(n: roxmltree::Node<'_, '_>, depth: u8) -> Result<Self> {
        if depth >= 60 {
            return Err(Error::Limit("CSL nesting"));
        }
        if n.attributes().any(|a| a.value().len() > 4096 || (a.name() == "initialize-with" && a.value().len() > 64)) {
            return Err(Error::Limit("CSL attribute"));
        }
        let attrs =
            n.attributes().map(|a| (a.name().to_owned(), mark::stripped(a.value()).into_owned())).collect::<Vec<_>>();
        let bare = !attrs.iter().any(|(key, _)| DRESS.contains(&key.as_str()));
        let kind = n.tag_name().name();
        let mut tests = Vec::new();
        if matches!(kind, "if" | "else-if") {
            for (name, values) in &attrs {
                let Some(test) = Test::of(name) else { continue };
                tests.extend(values.split_whitespace().map(|v| (test, v.to_owned())));
            }
        }
        let text = if !n.children().any(|c| c.is_element()) {
            mark::stripped(n.text().unwrap_or("")).into_owned()
        } else {
            String::new()
        };
        let kids = n.children().filter(|n| n.is_element()).map(|c| Self::copy(c, depth + 1)).collect::<Result<_>>()?;
        Ok(Node { tag: kind.to_owned(), attrs, text, kids, bare, tests })
    }
    fn parse(xml: &str, root: &str) -> Result<Self> {
        if xml.len() > 2 * 1024 * 1024 {
            return Err(Error::Limit("CSL source"));
        }
        let doc = roxmltree::Document::parse_with_options(
            xml,
            roxmltree::ParsingOptions { allow_dtd: false, nodes_limit: 65536, ..Default::default() },
        )
        .map_err(|e| invalid(&format!("XML ({e})")))?;
        if !doc.root_element().has_tag_name(root) {
            return Err(invalid(root));
        }
        Self::copy(doc.root_element(), 0)
    }
}
#[derive(Default)]
pub(super) struct Locale {
    pub lang: String,
    terms: BTreeMap<String, BTreeMap<String, [String; 2]>>,
    pub dates: BTreeMap<String, Node>,
    pub genders: BTreeMap<String, String>,
    pub options: Node,
}
impl Locale {
    fn from_tree(mut root: Node) -> Self {
        let mut out = Self { lang: root.get("lang").to_owned(), ..Default::default() };
        for v in std::mem::take(&mut root.kids) {
            match v.tag.as_str() {
                "date" => {
                    out.dates.insert(v.get("form").to_owned(), v);
                }
                "style-options" => out.options = v,
                "terms" => {
                    for term in v.elements("term") {
                        let value = |k| term.child(k).map_or_else(|| term.text.clone(), |n| n.text.clone());
                        // An ordinal that belongs to one number only has a name of its own.
                        let whole = term.get("match") == "whole-number" && term.get("name") != "ordinal";
                        let name = match term.get("match") {
                            _ if whole => format!("{}=", term.get("name")),
                            "last-two-digits" => format!("{}~", term.get("name")),
                            _ => term.get("name").into(),
                        };
                        if let Some(gender) = term.attr("gender") {
                            out.genders.insert(name.clone(), gender.into());
                        }
                        let form = term.attr("gender-form").or_else(|| term.attr("form")).unwrap_or("long");
                        out.terms.entry(name).or_default().insert(form.into(), [value("single"), value("multiple")]);
                    }
                }
                _ => (),
            }
        }
        out
    }
    pub(super) fn from_xml(xml: &str) -> Result<Arc<Self>> {
        Ok(Arc::new(Self::from_tree(Node::parse(xml, "locale")?)))
    }
    pub fn load(tag: &str) -> Result<Arc<Self>> {
        let item = catalog().locales.get(pick_locale(tag)).ok_or_else(|| invalid("locale"))?;
        item.locale.get_or_init(|| Self::from_xml(&item.source()?)).clone()
    }
    pub fn term(&self, name: &str, form: &str, plural: bool) -> Option<&str> {
        self.terms.get(name)?.get(form).map(|v| v[usize::from(plural)].as_str())
    }
}

pub(super) struct Style {
    pub root: Node,
    pub macros: BTreeMap<String, Node>,
    pub locales: Vec<Locale>,
    pub numeric: bool,
    pub note: bool,
    pub locator: bool,
    /// Whether citations go back to the number of the first note.
    pub note_numbers: bool,
    pub explicit_year_suffix: bool,
    /// Whether something is said only of works that read the same.
    pub ambiguous: bool,
    /// Whether citations can set initials.
    pub initials: bool,
    /// Whether any layout is for the works in some languages.
    pub languages: bool,
    /// Whether any "et al." is in italics.
    pub italic_others: bool,
    /// Whether each citation tells the given names of its people apart.
    pub tells_names: bool,
    pub chinese: bool,
}
impl Style {
    pub fn load(selector: &str) -> Result<Arc<Self>> {
        if selector.trim_start().starts_with('<') {
            return Ok(Arc::new(Self::parse(selector.trim_start())?));
        }
        let entry = catalog()
            .styles
            .get(selector)
            .ok_or_else(|| Error::Unsupported(format!("unknown CSL style {selector:?}")))?;
        entry.style.get_or_init(|| Ok(Arc::new(Self::parse(&entry.source()?)?))).clone()
    }
    fn parse(raw: &str) -> Result<Self> {
        let mut root = Node::parse(raw, "style")?;
        let mut macros = BTreeMap::new();
        let mut locales = vec![];
        let mut numeric = false;
        for child in std::mem::take(&mut root.kids) {
            match child.tag.as_str() {
                "macro" => {
                    let id = child.get("name").to_owned();
                    if id.is_empty() || macros.insert(id, child).is_some() {
                        return Err(invalid("macro name"));
                    }
                }
                "locale" => locales.push(Locale::from_tree(child)),
                "info" => numeric = child.elements("category").any(|n| n.get("citation-format") == "numeric"),
                _ => root.kids.push(child),
            }
        }
        // Check the graph before executing any branch. Expansions use a
        // separate per-item budget, including repeated calls to small macros.
        fn validate<'a>(
            n: &'a Node,
            macros: &'a BTreeMap<String, Node>,
            stack: &mut BTreeSet<&'a str>,
            done: &mut BTreeSet<&'a str>,
            depth: usize,
        ) -> Result<()> {
            if depth > 72 {
                return Err(Error::Limit("CSL macro depth"));
            }
            if let Some(id) = n.attr("macro")
                && !done.contains(id)
            {
                if !stack.insert(id) {
                    return Err(invalid("recursive macro"));
                }
                let target = macros.get(id).ok_or_else(|| invalid(&format!("unknown macro {id:?}")))?;
                validate(target, macros, stack, done, depth + 1)?;
                stack.remove(id);
                done.insert(id);
            }
            for child in &n.kids {
                validate(child, macros, stack, done, depth + 1)?;
            }
            Ok(())
        }
        validate(&root, &macros, &mut BTreeSet::new(), &mut BTreeSet::new(), 0)?;
        let citation =
            root.child("citation").filter(|c| c.child("layout").is_some()).ok_or_else(|| invalid("citation layout"))?;
        fn contains(
            n: &Node,
            k: &str,
            macros: &BTreeMap<String, Node>,
            seen: &mut BTreeSet<String>,
            depth: usize,
        ) -> bool {
            if depth > 64 {
                return false;
            }
            if n.get("variable") == k {
                return true;
            }
            if let Some(id) = n.attr("macro")
                && seen.insert(id.to_owned())
                && let Some(m) = macros.get(id)
                && contains(m, k, macros, seen, depth + 1)
            {
                return true;
            }
            n.kids.iter().any(|c| contains(c, k, macros, seen, depth + 1))
        }
        numeric |= contains(citation, "citation-number", &BTreeMap::new(), &mut BTreeSet::new(), 0);
        let locator = contains(citation, "locator", &macros, &mut BTreeSet::new(), 0);
        let note_numbers = contains(citation, "first-reference-note-number", &macros, &mut BTreeSet::new(), 0);
        let note = root.get("class") == "note";
        let ambiguous = raw.contains(" disambiguate=");
        let italic_others = {
            let italic = |n: &Node| n.tag == "et-al" && n.get("font-style") == "italic";
            root.any(&italic) || macros.values().any(|n| n.any(&italic))
        };
        let languages = root.any(&|n| n.tag == "layout" && n.has("locale"));
        let tells_names = root.child("citation").is_some_and(|n| {
            n.is("disambiguate-add-givenname") && matches!(n.get("givenname-disambiguation-rule"), "" | "by-cite")
        });
        let initials = root.child("citation").is_some_and(|n| n.mentions("initialize-with", &macros));
        let explicit_year_suffix = raw.contains("variable=\"year-suffix\"") || raw.contains("variable='year-suffix'");
        let chinese = raw.contains("gb-t-7714") || raw.contains("GB/T 7714");
        Ok(Self {
            root,
            macros,
            locales,
            numeric,
            note,
            locator,
            note_numbers,
            explicit_year_suffix,
            ambiguous,
            initials,
            tells_names,
            italic_others,
            languages,
            chinese,
        })
    }
}
