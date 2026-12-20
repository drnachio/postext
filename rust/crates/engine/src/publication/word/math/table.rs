//! Alignment rows become Word equation arrays. Matrices retain their
//! rectangular dimensions and groups of columns with equal alignment.
use super::{Error, Node, Result, Writer};
use std::fmt::Write;

impl Writer {
    pub(super) fn table(&mut self, node: &Node) -> Result<()> {
        let rows = node.children();
        if rows.iter().any(|r| r.name() != "mtr") {
            return Err(Error::Unsupported("labelled row in Office Math".into()));
        }
        if node.attribute("displaystyle") == Some("true") {
            self.out.push_str("<m:eqArr>");
            for row in rows {
                self.out.push_str("<m:e>");
                for (i, c) in row.children().iter().enumerate() {
                    if i != 0 {
                        self.run("&", None)?
                    }
                    self.row(c.children(), true)?;
                }
                self.out.push_str("</m:e>");
            }
            self.out.push_str("</m:eqArr>");
            return Ok(());
        }
        let count = rows.iter().map(|r| r.children().len()).max().unwrap_or_default().max(1);
        if count > 64 {
            return Err(Error::Limit("Office Math matrix columns"));
        }
        let mut aligns = node.attribute("columnalign").unwrap_or("").split_ascii_whitespace();
        let mut cols = ["center"; 64];
        let mut current = "center";
        for slot in &mut cols[..count] {
            if let Some(v) = aligns.next() {
                current = match v {
                    "right" | "left" => v,
                    _ => "center",
                };
            }
            *slot = current;
        }
        self.out.push_str("<m:m><m:mPr><m:mcs>");
        for group in cols[..count].chunk_by(|x, y| x == y) {
            write!(
                self.out,
                r#"<m:mc><m:mcPr><m:count m:val="{}"/><m:mcJc m:val="{}"/></m:mcPr></m:mc>"#,
                group.len(),
                group[0]
            )?;
        }
        self.out.push_str("</m:mcs></m:mPr>");
        for row in rows {
            self.out.push_str("<m:mr>");
            for i in 0..count {
                self.out.push_str("<m:e>");
                if let Some(cell) = row.children().get(i) {
                    self.row(cell.children(), false)?
                }
                self.out.push_str("</m:e>");
            }
            self.out.push_str("</m:mr>");
        }
        if rows.is_empty() {
            self.out.push_str("<m:mr><m:e></m:e></m:mr>")
        }
        self.out.push_str("</m:m>");
        Ok(())
    }
}
