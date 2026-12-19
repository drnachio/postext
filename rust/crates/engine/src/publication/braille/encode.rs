use super::{Edition, ascii};
use crate::publication::{ExportOptions, Format};
use crate::xml::DoubleQuoted as Xml;
use crate::{Error, Result};
use std::fmt::Write;

fn identifier(title: &str) -> String {
    let mut id = String::new();
    let mut gap = false;
    for c in title.chars().flat_map(char::to_lowercase) {
        if c.is_ascii_alphanumeric() {
            if gap && !id.is_empty() {
                id.push('-')
            }
            id.push(c);
            gap = false;
        } else {
            gap = true
        }
    }
    if id.is_empty() {
        id.push_str("book")
    }
    format!("postext-{id}")
}

impl Edition {
    /// Encode North American Braille ASCII, including the final CR LF and
    /// form feed on every page. All rows retain their leading blank cells.
    pub fn to_brf(&self) -> Result<Vec<u8>> {
        self.check()?;
        let mut out = Vec::new();
        for page in &self.pages {
            for line in page {
                out.extend_from_slice(ascii(line).trim_end_matches(' ').as_bytes());
                out.extend_from_slice(b"\r\n");
            }
            out.push(12)
        }
        Ok(out)
    }

    /// Write PEF 2008-1 using the requested duplex mode, metadata identifier
    /// and date. A missing date is omitted. No system clock is read.
    pub fn to_pef(&self, options: &ExportOptions) -> Result<String> {
        self.check()?;
        let meta = &options.metadata;
        let id = if meta.identifier.is_empty() { identifier(&self.title) } else { meta.identifier.clone() };
        let mut s = String::from(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<pef version=\"2008-1\" xmlns=\"http://www.daisy.org/ns/2008/pef\">\n  <head>\n    <meta xmlns:dc=\"http://purl.org/dc/elements/1.1/\">\n      <dc:format>application/x-pef+xml</dc:format>\n",
        );
        writeln!(s, "      <dc:identifier>{}</dc:identifier>", Xml(&id))?;
        writeln!(s, "      <dc:title>{}</dc:title>", Xml(&self.title))?;
        writeln!(s, "      <dc:language>{}</dc:language>", Xml(&self.language))?;
        if !meta.date.is_empty() {
            writeln!(s, "      <dc:date>{}</dc:date>", Xml(&meta.date))?
        }
        s.push_str("    </meta>\n  </head>\n  <body>\n");
        writeln!(
            s,
            "    <volume cols=\"{}\" rows=\"{}\" rowgap=\"0\" duplex=\"{}\">",
            self.settings.cells_per_line, self.settings.lines_per_page, options.braille.duplex
        )?;
        s.push_str("      <section>\n");
        for page in &self.pages {
            s.push_str("        <page>\n");
            for line in page {
                if line.is_empty() {
                    s.push_str("          <row/>\n")
                } else {
                    writeln!(s, "          <row>{}</row>", line.trim_end_matches(super::BLANK))?
                }
            }
            s.push_str("        </page>\n");
            if s.len() > options.max_bytes {
                return Err(Error::Limit("publication bytes"));
            }
        }
        s.push_str("      </section>\n    </volume>\n  </body>\n</pef>\n");
        if s.len() > options.max_bytes {
            return Err(Error::Limit("publication bytes"));
        }
        Ok(s)
    }
    pub(in crate::publication) fn encode(&self, format: Format, options: &ExportOptions) -> Result<Vec<u8>> {
        match format {
            Format::Pef => Ok(self.to_pef(options)?.into_bytes()),
            Format::Brf => self.to_brf(),
            _ => Err(Error::Unsupported("expected BRF or PEF".into())),
        }
    }
}
