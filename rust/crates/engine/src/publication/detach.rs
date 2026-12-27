//! The pictures and fonts of an HTML publication as files beside it.
use super::{Companion, Format, Publication};
use crate::{Error, Result};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use std::collections::{BTreeMap, BTreeSet};

const TYPES: &[(&str, &str)] = &[
    ("image/png", "png"),
    ("image/jpeg", "jpg"),
    ("image/gif", "gif"),
    ("image/webp", "webp"),
    ("image/svg+xml", "svg"),
    ("font/ttf", "ttf"),
    ("font/otf", "otf"),
];

impl Publication {
    /// Move the pictures and fonts that an HTML page carries to files of
    /// `folder`, which goes beside the page. A picture shown several times
    /// becomes one file.
    ///
    /// ```
    /// use postext_engine::{Result, Snapshot, publication::Format};
    /// fn page(view: &Snapshot) -> Result<()> {
    ///     let mut page = view.export(Format::HtmlReflowable)?;
    ///     page.detach("assets")?;
    ///     for file in &page.files {
    ///         println!("{}", file.name);
    ///     }
    ///     Ok(())
    /// }
    /// ```
    pub fn detach(&mut self, folder: &str) -> Result<()> {
        if !matches!(self.format, Format::Html | Format::HtmlReflowable) {
            return Err(Error::Unsupported("only an HTML page carries its pictures and fonts".into()));
        }
        let html = std::str::from_utf8(&self.bytes).map_err(|_| Error::Export("the page is not UTF-8".into()))?;
        let mut out = String::with_capacity(html.len());
        let mut known = BTreeMap::new();
        let mut taken = BTreeSet::new();
        let mut marks = BTreeMap::new();
        let mut rest = html;
        while let Some(at) = rest.find("\"data:") {
            let (before, url) = rest.split_at(at + 1);
            out.push_str(before);
            rest = url;
            // Quotation marks are entities in the text of a book, so these
            // are addresses that the writer put there.
            if !["=\"", "url(\"", "\":\""].iter().any(|open| before.ends_with(open)) {
                continue;
            }
            // A page with several versions marks what they share after a `#`.
            let Some(whole) = url.find(['"', '#']).map(|end| &url[..end]) else { continue };
            let Some((mime, data)) = whole["data:".len()..].split_once(";base64,") else { continue };
            let Some((mime, extension)) = TYPES.iter().find(|(known, _)| *known == mime) else { continue };
            let count = known.len() + 1;
            if !known.contains_key(whole) {
                let kind = if mime.starts_with("font") { "font" } else { "picture" };
                let bytes = STANDARD.decode(data).map_err(|e| Error::Export(e.to_string()))?;
                let own = self.names.get(&bytes).map(|name| name.to_owned());
                let own = own.unwrap_or_else(|| format!("{kind}-{count:03}.{extension}"));
                let name = format!("{folder}/{}", alone(own, extension, &mut taken));
                self.files.push(Companion { name: name.clone(), mime, bytes });
                known.insert(whole, name);
            }
            let name = &known[whole];
            out.push_str(name);
            rest = &url[whole.len()..];
            // The mark goes, and the other versions have the name itself.
            if let Some(tail) = rest.strip_prefix("#pt-asset-") {
                let digits = tail.bytes().take_while(u8::is_ascii_digit).count();
                marks.insert(&tail[..digits], name.clone());
                rest = &tail[digits..];
            } else if let Some(key) = before.strip_suffix("\":\"").and_then(|s| s.rsplit('"').next()) {
                marks.insert(key, name.clone());
            }
        }
        out.push_str(rest);
        if !marks.is_empty() {
            out = named(&out, &marks);
        }
        self.bytes = out.into_bytes();
        Ok(())
    }
}

/// A name that no other file has, also where the case of letters does not
/// count, with an ending of its type.
fn alone(name: String, extension: &str, taken: &mut BTreeSet<String>) -> String {
    let (stem, own) = name.rsplit_once('.').unwrap_or((&name, ""));
    let same = own.eq_ignore_ascii_case(extension) || extension == "jpg" && own.eq_ignore_ascii_case("jpeg");
    let (stem, own) = if same { (stem, own) } else { (&*name, extension) };
    let mut out = format!("{stem}.{own}");
    let mut n = 2;
    while !taken.insert(out.to_lowercase()) {
        out = format!("{stem}-{n}.{own}");
        n += 1;
    }
    out
}

/// The page with the names of the files in place of the marks.
fn named(html: &str, marks: &BTreeMap<&str, String>) -> String {
    const MARK: &str = "=\"pt-asset:";
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(at) = rest.find(MARK) {
        let (before, tail) = rest.split_at(at + 2);
        out.push_str(before);
        let digits = &tail["pt-asset:".len()..];
        let end = digits.find('"').unwrap_or(0);
        rest = tail;
        if let Some(name) = marks.get(&digits[..end]) {
            out.push_str(name);
            rest = &digits[end..];
        }
    }
    out.push_str(rest);
    // The list of the pictures that the first version lacks.
    let list = out.find("id=\"pt-versions-data\"").and_then(|from| {
        let start = from + out[from..].find("\"assets\":{")? + "\"assets\":{".len();
        Some(start..start + out[start..].find('}')?)
    });
    if let Some(list) = list {
        out.replace_range(list, "");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_becomes_one_file() {
        let html = "<style>a{src:url(\"data:font/ttf;base64,Zm9udA==\")}</style><img src=\"data:image/png;base64,cG5n\"/>\
            <p>&quot;data:image/png;base64,cG5n&quot; \u{e1}</p><img src=\"data:image/png;base64,cG5n\"/>";
        let bytes = html.as_bytes().to_vec();
        let mut page = Publication {
            format: Format::Html,
            bytes,
            files: vec![],
            diagnostics: vec![],
            weight: None,
            names: Default::default(),
        };
        page.detach("assets").unwrap();
        let text = String::from_utf8(page.bytes).unwrap();
        assert_eq!(text.matches("assets/picture-002.png").count(), 2);
        assert!(text.contains("url(\"assets/font-001.ttf\")") && text.contains("&quot;data:image/png"));
        let files: Vec<_> = page.files.iter().map(|file| (file.mime, file.bytes.as_slice())).collect();
        assert_eq!(files, [("font/ttf", b"font".as_slice()), ("image/png", b"png")]);
        page = Publication {
            format: Format::Pdf,
            bytes: vec![],
            files: vec![],
            diagnostics: vec![],
            weight: None,
            names: Default::default(),
        };
        assert!(page.detach("assets").is_err());
    }
}
