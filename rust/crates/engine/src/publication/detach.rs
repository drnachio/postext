//! The pictures and fonts of an HTML publication as files beside it.
use super::{Companion, Format, Publication};
use crate::{Error, Result};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use std::collections::BTreeMap;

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
        let mut names = BTreeMap::new();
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
            let count = names.len() + 1;
            if !names.contains_key(whole) {
                let kind = if mime.starts_with("font") { "font" } else { "picture" };
                let name = format!("{folder}/{kind}-{count:03}.{extension}");
                let bytes = STANDARD.decode(data).map_err(|e| Error::Export(e.to_string()))?;
                self.files.push(Companion { name: name.clone(), mime, bytes });
                names.insert(whole, name);
            }
            out.push_str(&names[whole]);
            rest = &url[whole.len()..];
        }
        out.push_str(rest);
        self.bytes = out.into_bytes();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_becomes_one_file() {
        let html = "<style>a{src:url(\"data:font/ttf;base64,Zm9udA==\")}</style><img src=\"data:image/png;base64,cG5n\"/>\
            <p>&quot;data:image/png;base64,cG5n&quot; \u{e1}</p><img src=\"data:image/png;base64,cG5n\"/>";
        let bytes = html.as_bytes().to_vec();
        let mut page = Publication { format: Format::Html, bytes, files: vec![], diagnostics: vec![], weight: None };
        page.detach("assets").unwrap();
        let text = String::from_utf8(page.bytes).unwrap();
        assert_eq!(text.matches("assets/picture-002.png").count(), 2);
        assert!(text.contains("url(\"assets/font-001.ttf\")") && text.contains("&quot;data:image/png"));
        let files: Vec<_> = page.files.iter().map(|file| (file.mime, file.bytes.as_slice())).collect();
        assert_eq!(files, [("font/ttf", b"font".as_slice()), ("image/png", b"png")]);
        page = Publication { format: Format::Pdf, bytes: vec![], files: vec![], diagnostics: vec![], weight: None };
        assert!(page.detach("assets").is_err());
    }
}
