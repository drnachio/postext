//! What the custom properties of a file say about the export it came
//! from. They stay in a file whose editor drops the export map. Google
//! Docs keeps them, with the bookmarks.
use super::Index;

/// A chapter of the export, by short digests of its file name and text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Entry {
    pub id: String,
    pub text: String,
    /// Counter of the first fragment of the chapter.
    pub first: u64,
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Trace {
    pub id: String,
    pub fixed: bool,
    pub engine: String,
    pub plain: Option<bool>,
    /// Digests of the text, the resources and the settings, together or
    /// not at all.
    pub digest: Option<[String; 3]>,
    pub fragments: Option<u64>,
    pub chapters: Option<Vec<Entry>>,
}

/// The number a fragment name was made from.
pub(super) fn counter(id: &str) -> Option<u64> {
    let id = id.strip_prefix('~').unwrap_or(id);
    // A sign or a capital would name another fragment by the same number.
    id.bytes().all(|b| b.is_ascii_digit() || b.is_ascii_lowercase()).then(|| u64::from_str_radix(id, 36).ok()).flatten()
}

impl Trace {
    pub(super) fn read(props: &Index<String>) -> Option<Self> {
        let get = |name: &str| props.get(name).map(|v| v.trim());
        let id = get("exportId").filter(|v| !v.is_empty())?.to_owned();
        let mut out = Self {
            id,
            fixed: get("variant") == Some("formatted"),
            engine: get("version").unwrap_or_default().to_owned(),
            plain: match get("design") {
                Some("book") => Some(false),
                Some("plain") => Some(true),
                _ => None,
            },
            ..Self::default()
        };
        if let Some(digest) = get("digest") {
            let part = |name: &str| {
                digest
                    .split(' ')
                    .find_map(|p| p.strip_prefix(name)?.strip_prefix('='))
                    .filter(|v| !v.is_empty())
                    .map(str::to_owned)
            };
            if let (Some(text), Some(resources), Some(config)) = (part("text"), part("resources"), part("config")) {
                out.digest = Some([text, resources, config]);
            }
            out.fragments = part("fragments").and_then(|v| v.parse().ok());
        }
        if let Some(count) = get("chapters").and_then(|v| v.parse::<usize>().ok()) {
            let hex = |s: &str| s.len() == 8 && s.bytes().all(|b| b.is_ascii_hexdigit());
            let entry = |item: &str| {
                let mut parts = item.split('.');
                let (id, text, first) = (parts.next()?, parts.next()?, counter(parts.next()?)?);
                (parts.next().is_none() && hex(id) && hex(text)).then(|| Entry {
                    id: id.into(),
                    text: text.into(),
                    first,
                })
            };
            let list: Vec<_> = (1..)
                .map_while(|n| get(&format!("chapters.{n}")))
                .flat_map(str::split_ascii_whitespace)
                .filter_map(entry)
                .collect();
            // A list that an editor cut short says nothing.
            out.chapters = (list.len() == count).then_some(list);
        }
        Some(out)
    }
}
